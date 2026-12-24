//! The intro heard with no window and no device, for its mix to be measured.

use super::reel::{Reel, Shot};
use crate::audio::Audio;
use glam::Vec3;

const FRAMES: u32 = 60;
/// Seconds its last sounds are given.
const RINGS: f64 = 3.0;

/// Its card, its shots each to the second, and what rings after them; interleaved stereo at `rate`.
pub fn film_heard(rate: u32, night: bool, mono: bool) -> Result<Vec<f32>, String> {
    let reel = Reel::load()?;
    let (mut audio, mut mixer) = Audio::offline(rate);
    audio.begin_film();
    if !audio.wait_loaded() {
        return Err("the sound kit does not load".to_owned());
    }
    audio.listening(night, mono);
    let mut buffer = vec![0.0; (rate / FRAMES) as usize * 2];
    let mut heard = Vec::new();
    let mut run = |audio: &mut Audio, seconds: f64, shot: Option<&Shot>| {
        for frame in 0..(seconds * f64::from(FRAMES)).round() as u32 {
            let [from, to] = [frame, frame + 1].map(|frame| f64::from(frame) / f64::from(FRAMES));
            let sounds = shot.map_or(&[][..], |shot| &shot.sounds);
            for due in sounds.iter().filter(|due| (from..to).contains(&due.at)) {
                audio.film(&due.sound);
            }
            audio.on_frame(1.0 / FRAMES as f32, Vec3::ZERO, Vec3::NEG_Z, None);
            mixer.render(&mut buffer);
            heard.extend_from_slice(&buffer);
        }
    };
    audio.film_score(Some(&reel.card.score));
    run(&mut audio, reel.card.seconds, None);
    for shot in &reel.shots {
        if let Some(act) = &shot.score {
            audio.film_score(Some(act));
        }
        run(&mut audio, shot.seconds, Some(shot));
    }
    run(&mut audio, RINGS, None);
    Ok(heard)
}
