//! Plays one sound file on the default output device and waits for it to end.
//!
//! `cargo run -p shoal_audio --example play -- assets/audio/brawl/impact_0.wav`
//! (`SHOAL_AUDIO=silent` plays it to nowhere.)

use std::time::{Duration, Instant};

use shoal_audio::{AudioEngine, Bus, EngineConfig, VoiceParams};

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "assets/audio/brawl/impact_0.wav".into());
    let mut audio = AudioEngine::new(EngineConfig::default());
    println!("output: {}", audio.backend());
    let started = Instant::now();
    let clip = match audio.load(&path) {
        Ok(clip) => clip,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    println!(
        "{path}: {} ch, {:.2} s, decoded and resampled in {:.1} ms",
        clip.channels(),
        clip.duration(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    let voice = audio.play(&clip, VoiceParams::on(Bus::Sfx));
    let deadline = Instant::now() + Duration::from_secs_f32(clip.duration().min(20.0) + 1.0);
    while audio.is_playing(voice) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        audio.update();
    }
    let stats = audio.stats();
    println!(
        "callbacks {} ({} frames each on average), mean {:.1} µs, max {:.1} µs",
        stats.renders,
        stats.frames / stats.renders.max(1),
        stats.mean_render_us,
        stats.max_render_us
    );
}
