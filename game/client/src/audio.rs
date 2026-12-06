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
//! - [`MatchAudio`], on the window thread: owns the output (not `Send`), the kit and the
//!   mix. Each frame it takes what was published, places each positional cue by its
//!   piece's world matrix and moves the listener, the beds, the hums and the ping.
//!
//! The kit's sounds decode on a thread of their own while the match is made; until they are
//! in, cues are dropped. Reads snapshots, events and poses only (D5): nothing here reaches
//! the sim.

// Until main.rs hooks the module in (the lead's), only the tests reach most of it.

use crate::match_loop::Seen;
use drawing::cue_planner::CuePlanner;
use drawing::fx_pieces;
use drawing::sinking_fx::whole;
use drawing::sound_cue::SoundCue;
use glam::{Mat4, Vec3};
use shell::GameSettings;
use shoal_audio::{AudioEngine, Bus, Controller, EngineConfig, Listener, Mixer, MixerConfig};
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
use sound::{Clips, CuePlayed, Ears, MatchSound, SoundKit};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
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

/// `assets/audio` of this checkout.
pub fn kit_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/audio")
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
    #[cfg_attr(not(test), allow(dead_code))]
    Offline(Controller),
}

impl Output {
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

/// The kit and its sounds, decoded.
struct Loaded {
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

/// The window thread's half: the output, the kit, the beds, the hums and the tune.
pub struct MatchAudio {
    out: Output,
    config: Arc<MatchConfig>,
    local_seat: i32,
    shared: Arc<Shared>,
    loading: Option<JoinHandle<Result<Loaded, String>>>,
    loaded: Option<Loaded>,
    sound: Option<MatchSound>,
    music: Music,
    rooms: RoomIndex,
    read_tick: i32,
    sinking: Sinking,
    /// What has been heard so far.
    pub heard: Heard,
}

impl MatchAudio {
    /// The match heard on the default output device (the silent backend with none, or with
    /// `SHOAL_AUDIO=silent`), the kit loading from `assets/audio` on a thread of its own.
    /// `local_seat` is the seat playing here: the match won by it rings the bell.
    pub fn new(config: &Arc<MatchConfig>, local_seat: i32) -> MatchAudio {
        let engine = AudioEngine::new(EngineConfig {
            max_voices: VOICES,
            ..EngineConfig::default()
        });
        println!("audio: {}", engine.backend());
        MatchAudio::with_output(Output::Engine(engine), config, local_seat, kit_dir())
    }

    #[cfg_attr(not(test), allow(dead_code))]
    /// The match heard into a mixer the caller pulls ([`Mixer::render`]): no device.
    pub fn offline(
        config: &Arc<MatchConfig>,
        local_seat: i32,
        sample_rate: u32,
    ) -> (MatchAudio, Mixer) {
        let (ctl, mixer) = shoal_audio::mixer(MixerConfig {
            sample_rate,
            max_voices: VOICES,
            command_capacity: 1024,
        });
        let audio = MatchAudio::with_output(Output::Offline(ctl), config, local_seat, kit_dir());
        (audio, mixer)
    }

    fn with_output(out: Output, config: &Arc<MatchConfig>, local_seat: i32, dir: PathBuf) -> Self {
        let rate = out.sample_rate();
        let loading = std::thread::Builder::new()
            .name("audio load".into())
            .spawn(move || {
                let kit = SoundKit::load(&dir)?;
                let mut clips = Clips::new(&kit, rate);
                for failed in clips.preload_effects(&kit) {
                    eprintln!("audio: {failed}");
                }
                if let Err(why) = clips.load(&kit.music.r#match) {
                    eprintln!("audio: {why}");
                }
                Ok(Loaded { kit, clips })
            })
            .expect("the audio loading thread");
        MatchAudio {
            out,
            config: Arc::clone(config),
            local_seat,
            shared: Arc::new(Shared {
                listener_seat: AtomicI32::new(local_seat),
                published: Mutex::new(Published::default()),
            }),
            loading: Some(loading),
            loaded: None,
            sound: None,
            music: Music::new(),
            rooms: RoomIndex::new(Arc::clone(&config.ship)),
            read_tick: -1,
            sinking: Sinking::default(),
            heard: Heard::default(),
        }
    }

    /// The match thread's half, to hand to `MatchLoop::hearing` before the match starts
    /// ticking. One per match.
    pub fn hearing(&self) -> Hearing {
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

    /// The settings' volumes on the mix ([`bus_volumes`]), moved to over [`VOLUME_RAMP`].
    pub fn set_volumes(&mut self, settings: &GameSettings) {
        let ctl = self.out.ctl();
        for (bus, gain) in bus_volumes(settings) {
            ctl.set_bus_volume(bus, gain, VOLUME_RAMP);
        }
    }

    /// Whether the kit has loaded, taking it in if it just has.
    pub fn is_loaded(&mut self) -> bool {
        if self.loading.as_ref().is_some_and(|t| t.is_finished()) {
            self.take_loaded();
        }
        self.loaded.is_some()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    /// Waits for the kit (tests, a shot).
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
                let ctl = self.out.ctl();
                let ears = Ears {
                    listener_seat: None,
                    local_seat: usize::try_from(self.local_seat).ok(),
                };
                let seed = self.config.match_seed as u64;
                let (kit, clips) = (&loaded.kit, &mut loaded.clips);
                self.sound = Some(MatchSound::start(ctl, clips, kit, true, ears, seed));
                self.music.play(ctl, clips, kit, Tune::Match);
                self.loaded = Some(loaded);
            }
            Ok(Err(why)) => eprintln!("audio: no sound kit: {why}"),
            Err(_) => eprintln!("audio: the kit's loading panicked"),
        }
    }

    /// Each frame on the window thread, `dt` seconds after the last: the ears at `eye` looking
    /// along `forward` (the camera's), and `piece` the world matrix of each piece of her as
    /// drawn this frame (`view::matrix(view::place(then, now, piece, alpha))`).
    pub fn on_frame(&mut self, dt: f32, eye: Vec3, forward: Vec3, piece: &dyn Fn(i32) -> Mat4) {
        self.is_loaded();
        let (cues, latest) = {
            let mut published = self.shared.published();
            (
                std::mem::take(&mut published.cues),
                published.latest.clone(),
            )
        };
        let ctl = self.out.ctl();
        ctl.set_listener(Listener {
            position: eye,
            forward: forward.normalize_or(Vec3::NEG_Z),
            up: Vec3::Y,
        });
        let (Some(loaded), Some(sound)) = (&mut self.loaded, &mut self.sound) else {
            ctl.update();
            return;
        };
        let (kit, clips) = (&loaded.kit, &mut loaded.clips);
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

impl Drop for MatchAudio {
    fn drop(&mut self) {
        let ctl = self.out.ctl();
        if let Some(sound) = &mut self.sound {
            sound.stop(ctl);
        }
        if let Some(loaded) = &self.loaded {
            self.music.stop(ctl, &loaded.kit);
        }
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
        let (mut audio, mut mixer) = MatchAudio::offline(&config, 0, RATE);
        assert!(audio.wait_loaded(), "the kit loads");
        let mut game = bots_match(&config);
        game.hearing = Some(audio.hearing());
        audio.set_listener_seat(Some(0));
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
                &piece,
            );
            mixer.render(&mut buffer);
            most_voices = most_voices.max(mixer.active_voices());
            loudest = buffer.iter().fold(loudest, |m, s| m.max(s.abs()));
            clipped += buffer.iter().filter(|s| s.abs() >= 0.999).count();
            samples += buffer.len();
        }

        let heard = &audio.heard;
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
        let (mut audio, mut mixer) = MatchAudio::offline(&config, 0, RATE);
        assert!(audio.wait_loaded());
        let mut game = bots_match(&config);
        game.hearing = Some(audio.hearing());
        let per_tick = (RATE as f64 * Ticks::SECONDS_PER_TICK) as usize;
        let mut buffer = vec![0.0f32; per_tick * 2];
        let mut frame = |audio: &mut MatchAudio, game: &mut MatchLoop, mixer: &mut Mixer| {
            game.step();
            let (then, now) = (&game.then, &game.now);
            let camera = view::eye(then, now, 0, now.seats[0].facing, 0.0, 1.0);
            let piece = |p: i32| {
                let (at, turn) = view::place(then, now, p, 1.0);
                view::matrix(at, turn)
            };
            let dt = Ticks::SECONDS_PER_TICK as f32;
            audio.on_frame(dt, camera.position, camera.forward(), &piece);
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
        let (mut audio, _mixer) = MatchAudio::offline(&config, 0, RATE);
        let mut game = bots_match(&config);
        game.hearing = Some(audio.hearing());
        for _ in 0..30 * 20 {
            game.step();
        }
        let pending = audio.shared.published().cues.len();
        assert!(pending > 0 && pending <= MAX_PENDING, "{pending}");
        assert_eq!(
            audio.shared.published().latest.as_ref().map(|l| l.tick),
            Some(game.now.tick)
        );
        audio.wait_loaded();
        audio.on_frame(0.016, Vec3::new(0.0, 5.0, 0.0), Vec3::X, &|_| {
            Mat4::IDENTITY
        });
        assert!(audio.shared.published().cues.is_empty(), "taken");
        assert_eq!(audio.heard.cues, pending);
    }

    #[test]
    fn the_listening_seat_is_the_planners() {
        let config = trawler();
        let (audio, _mixer) = MatchAudio::offline(&config, 2, RATE);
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
}
