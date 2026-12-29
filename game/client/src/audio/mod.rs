//! The match heard: planned on the match thread, mixed on the window's (ADR 0007).

mod aboard;
mod arriving;
mod hearing;
mod match_audio;
#[cfg(test)]
mod tests;
mod turns;

pub use hearing::Hearing;
pub use match_audio::MatchAudio;

use glam::{Mat4, Vec3};
use shell::GameSettings;
use shoal_audio::{
    AudioEngine, Bus, Controller, EngineConfig, Listener, Mixer, MixerConfig, Space, Squeeze,
};
use shoal_os::thread::JoinHandle;
use sim::match_config::MatchConfig;
use sound::ambience::Surroundings;
use sound::captions::Caption;
use sound::film::Film;
use sound::kept::Kept;
use sound::music::{Music, Tune};
use sound::ui::UiEvent;
use sound::{acoustics, readings, Clips, MatchSound, SoundKit};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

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

pub(crate) enum Output {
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

    pub(crate) fn ctl(&mut self) -> &mut Controller {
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
    pub(crate) kit: SoundKit,
    clips: Clips,
}

impl Loaded {
    fn read(rate: u32) -> Result<Loaded, String> {
        let started = shoal_os::time::Instant::now();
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

impl Heard {
    fn kind(&mut self, name: String) -> &mut usize {
        self.kinds.entry(name).or_default()
    }
}

pub struct Audio {
    pub(crate) out: Output,
    loading: Option<JoinHandle<Result<Loaded, String>>>,
    pub(crate) loaded: Option<Loaded>,
    pub(crate) music: Music,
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
    /// The log has said that the device took nothing for a while.
    stall_told: bool,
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
        let loading = shoal_os::thread::Builder::new()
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
            stall_told: false,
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
        if ctl.dropped() > 0 && !self.stall_told {
            self.stall_told = true;
            log::warn!("audio: the device took nothing for a while, and sounds were lost");
        }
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
                let told = game.on_frame(ctl, loaded, dt, eye, piece, self.musicless);
                if told.sought_back {
                    self.music.leave_match(ctl);
                }
                let score = &mut self.music.score;
                let (kit, clips) = (&loaded.kit, &mut loaded.clips);
                for (moment, within) in told.moments {
                    score.moment(ctl, clips, kit, moment, within);
                }
                score.update(ctl, clips, kit, dt, game.tension);
                score.dull(ctl, told.dulled);
            }
            (Some(_), None) => {}
            (None, _) => {
                let (kit, clips) = (&loaded.kit, &mut loaded.clips);
                let menu = self
                    .menu
                    .get_or_insert_with(|| MatchSound::start(ctl, clips, kit, false, 1));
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

    pub(crate) fn heard(&self) -> Heard {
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
