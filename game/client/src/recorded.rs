//! A match heard with no device, for `listen` and the tests.

use crate::audio::{Audio, Heard};
use crate::match_loop::MatchLoop;
use crate::view;
use crate::wish::Wish;
use glam::Vec3;
use shoal_audio::{Bus, Mixer, Space};
use sim::match_config::MatchConfig;
use sim::ticks::Ticks;
use sound::captions::Caption;
use sound::score::Moment;
use std::sync::{Arc, Mutex};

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
                shoal_os::thread::yield_now();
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
                crate::waterline::waterline(&config.ship),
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
