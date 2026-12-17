//! The score by the stakes, and its layers kept in step with the tune (ADR 0180).

use std::path::PathBuf;

use shoal_audio::{mixer, Clip, Controller, Mixer, MixerConfig};
use sound::music::{Music, Tune};
use sound::score::*;
use sound::{Clips, SoundKit};

const RATE: u32 = 48_000;

const CALM: Stakes = Stakes {
    sinking: false,
    left: 8,
    seats: 8,
    over_sea: 8.0,
    under: false,
    heat: 0.0,
    warmth: 1.0,
};

fn kit() -> SoundKit {
    SoundKit::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/audio"))
        .expect("assets/audio/soundkit.json")
}

fn rig(kit: &SoundKit) -> (Controller, Mixer, Clips) {
    let (ctl, mix) = mixer(MixerConfig {
        sample_rate: RATE,
        max_voices: 16,
        command_capacity: 256,
    });
    let mut clips = Clips::new(kit, RATE);
    let tone = vec![0.1; 4_800];
    for name in kit.files.keys() {
        clips.insert(name, Clip::from_interleaved(1, RATE, &tone, RATE));
    }
    (ctl, mix, clips)
}

#[test]
fn the_tension_climbs_as_she_goes_down_and_seats_go_out() {
    let struck = Stakes {
        sinking: true,
        ..CALM
    };
    let climb = [
        CALM,
        struck,
        Stakes { left: 5, ..struck },
        Stakes {
            left: 4,
            over_sea: 1.0,
            ..struck
        },
        Stakes { left: 3, ..struck },
    ]
    .map(|stakes| tension(&stakes));
    assert!(climb.is_sorted_by(|a, b| a < b), "{climb:?}");
    assert_eq!(climb[0], 0.0);
    let drowning = Stakes {
        under: true,
        ..struck
    };
    let freezing = Stakes {
        warmth: 0.0,
        ..struck
    };
    assert!(tension(&drowning) >= 0.8 && tension(&freezing) >= 0.8);
    assert_eq!(tension(&Stakes { left: 2, ..struck }), 1.0);
}

#[test]
fn the_layers_come_in_one_after_another() {
    assert_eq!(layers(0.0), [0.0; 3]);
    assert_eq!(layers(1.0), [1.0; 3]);
    let [dread, pulse, drive] = layers(0.55);
    assert!(dread > pulse && pulse > 0.0 && drive == 0.0);
}

#[test]
fn a_layer_moves_on_the_bar_and_goes_slower_than_it_comes() {
    let kit = kit();
    let (mut ctl, _mix, mut clips) = rig(&kit);
    let mut music = Music::new();
    music.play(&mut ctl, &mut clips, &kit, Tune::Menu);
    assert_eq!(ctl.playing_count(), 1, "the menu has no score");
    music.play(&mut ctl, &mut clips, &kit, Tune::Match);
    let mut run = |seconds: f32, tension: f32| {
        for _ in 0..(seconds * 60.0) as usize {
            music.score.update(&mut ctl, &kit, 1.0 / 60.0, tension);
        }
        music.score.levels()
    };
    assert_eq!(run(BAR * 0.8, 1.0), [0.0; 3], "not before the bar is out");
    assert_eq!(run(BAR * 0.4, 1.0), [1.0; 3]);
    let falling = run(BAR, 0.0);
    assert!(
        falling.iter().all(|l| (0.6..0.7).contains(l)),
        "{falling:?}"
    );
    assert_eq!(run(BAR * 3.0, 0.0), [0.0; 3]);
}

#[test]
fn a_tension_that_lasts_is_let_go_but_never_the_worst() {
    let kit = kit();
    let after = |minutes: f32, tension: f32| {
        let (mut ctl, _mix, mut clips) = rig(&kit);
        let mut music = Music::new();
        music.play(&mut ctl, &mut clips, &kit, Tune::Match);
        for _ in 0..(minutes * 600.0) as usize {
            music.score.update(&mut ctl, &kit, 0.1, tension);
        }
        music.score.levels()
    };
    let (soon, late) = (after(0.1, 0.85), after(4.0, 0.85));
    assert!(soon[2] > 0.3, "{soon:?}");
    assert!(late[2] == 0.0 && late[1] > 0.3, "the drums stay: {late:?}");
    assert_eq!(after(4.0, 1.0), [1.0; 3]);
}

/// Loops of whole bars stay together for as long as a match lasts.
#[test]
fn the_tune_and_its_layers_are_whole_bars() {
    let kit = kit();
    let mut clips = Clips::new(&kit, RATE);
    let names = kit.music.layers.iter().map(|layer| &layer.file);
    for name in names.chain([&kit.music.r#match]) {
        let bytes = std::fs::read(kit.path(name).expect("a file")).expect("read");
        if bytes.starts_with(b"version https://git-lfs") {
            eprintln!("{name}: an LFS pointer, not decoded");
            continue;
        }
        let frames = clips.load(name).expect("decoded").frames();
        let bar = (f64::from(BAR) * f64::from(RATE)).round() as usize;
        assert_eq!(frames % bar, 0, "{name}: {frames} frames");
    }
}
