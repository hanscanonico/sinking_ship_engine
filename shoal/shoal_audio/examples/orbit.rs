//! A looping sound circling the listener: twice round in six seconds, 4 m out, the
//! listener facing -z. For the third second it goes "under water" (a 400 Hz low-pass over
//! every positional voice), then surfaces.
//!
//! `cargo run -p shoal_audio --example orbit [-- assets/audio/bonus/hum.wav]`

use std::time::{Duration, Instant};

use glam::Vec3;
use shoal_audio::{AudioEngine, Bus, EngineConfig, Listener, Spatial, VoiceParams};

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "assets/audio/ship/creak_3.wav".into());
    let mut audio = AudioEngine::new(EngineConfig::default());
    println!("output: {}", audio.backend());
    let clip = audio.load(&path).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    audio.set_listener(Listener {
        position: Vec3::ZERO,
        forward: Vec3::NEG_Z,
        up: Vec3::Y,
    });
    let radius = 4.0;
    let seconds = 6.0;
    let at = |t: f32| {
        let angle = t / seconds * 2.0 * std::f32::consts::TAU;
        Vec3::new(angle.sin() * radius, 0.0, -angle.cos() * radius)
    };
    let voice = audio.play(
        &clip,
        VoiceParams::on(Bus::Sfx)
            .looping()
            .fade_in(0.2)
            .at(Spatial::new(at(0.0), 1.0, 30.0)),
    );
    let start = Instant::now();
    let mut under = false;
    loop {
        let t = start.elapsed().as_secs_f32();
        if t >= seconds {
            break;
        }
        audio.set_position(voice, at(t));
        let now_under = (2.0..3.0).contains(&t);
        if now_under != under {
            under = now_under;
            audio.set_listener_lowpass(if under { Some(400.0) } else { None });
            println!(
                "{t:.1} s: {}",
                if under { "under water" } else { "surfaced" }
            );
        }
        audio.update();
        std::thread::sleep(Duration::from_millis(16));
    }
    audio.stop(voice, 0.3);
    std::thread::sleep(Duration::from_millis(400));
    let stats = audio.stats();
    println!(
        "callbacks {}, mean {:.1} µs, max {:.1} µs",
        stats.renders, stats.mean_render_us, stats.max_render_us
    );
}
