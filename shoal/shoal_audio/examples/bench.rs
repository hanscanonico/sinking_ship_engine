//! Times the mixer's callback: µs to render one buffer with N voices sounding.
//!
//! `cargo run -p shoal_audio --release --example bench` (no device opened).

use std::time::Instant;

use glam::Vec3;
use shoal_audio::{mixer, Bus, Clip, Listener, MixerConfig, Spatial, VoiceParams};

fn main() {
    let rate = 48_000;
    let buffer_frames = 480; // 10 ms, WASAPI's usual shared-mode period
    let mono: Vec<f32> = (0..rate * 2)
        .map(|k| (k as f32 * 0.031).sin() * 0.1)
        .collect();
    let stereo: Vec<f32> = (0..rate * 4)
        .map(|k| (k as f32 * 0.017).sin() * 0.1)
        .collect();
    let mono = Clip::from_interleaved(1, rate, &mono, rate);
    let stereo = Clip::from_interleaved(2, rate, &stereo, rate);
    println!(
        "buffer {buffer_frames} frames at {rate} Hz ({:.1} ms of audio)",
        buffer_frames as f64 * 1000.0 / rate as f64
    );
    println!(
        "{:>7} {:>10} {:>10} {:>10} {:>12}",
        "voices", "mean µs", "p99 µs", "max µs", "% of budget"
    );
    for &voices in &[1usize, 8, 32, 64, 128, 256] {
        let (mut ctl, mut mix) = mixer(MixerConfig {
            sample_rate: rate,
            max_voices: voices,
            command_capacity: 1024,
        });
        ctl.set_listener(Listener::default());
        ctl.set_listener_lowpass(Some(2_000.0));
        for v in 0..voices {
            let angle = v as f32 * 0.7;
            let params = match v % 4 {
                // Three in four positional (mono, filtered by the listener), one in four in the head (stereo).
                0 => VoiceParams::on(Bus::Ambience)
                    .looping()
                    .pitch(1.0 + v as f32 * 0.001),
                _ => VoiceParams::on(Bus::Sfx)
                    .looping()
                    .pitch(0.8 + (v % 7) as f32 * 0.07)
                    .at(Spatial::new(
                        Vec3::new(angle.cos() * 5.0, 0.0, angle.sin() * 5.0),
                        2.0,
                        40.0,
                    )),
            };
            ctl.play(if v % 4 == 0 { &stereo } else { &mono }, params);
        }
        let mut out = vec![0.0f32; buffer_frames * 2];
        for _ in 0..50 {
            mix.render(&mut out);
        }
        let mut times: Vec<f64> = (0..2000)
            .map(|_| {
                let t = Instant::now();
                mix.render(&mut out);
                t.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        assert_eq!(mix.active_voices(), voices);
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        let budget = buffer_frames as f64 * 1e6 / rate as f64;
        println!(
            "{voices:>7} {mean:>10.1} {:>10.1} {:>10.1} {:>11.2}%",
            times[times.len() * 99 / 100],
            times[times.len() - 1],
            mean / budget * 100.0
        );
    }
}
