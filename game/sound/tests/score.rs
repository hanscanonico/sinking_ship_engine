//! The score by the stakes: its layers, kept in step, and the moments across them (ADR 0180, 0351).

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
    let hiss = |at: u16| 0.1 * (f32::from(at) * std::f32::consts::TAU / 8.0).sin();
    let tone: Vec<f32> = (0..4_800).map(hiss).collect();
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

/// How far in each layer is at a tension just reached.
fn levels(kit: &SoundKit, tension: f32) -> Vec<f32> {
    let layers = kit.music.layers.iter();
    layers.map(|layer| heard(layer, tension, 0.0)).collect()
}

#[test]
fn the_layers_come_in_one_after_another_and_the_calm_one_goes() {
    let kit = kit();
    let struck = tension(&Stakes {
        sinking: true,
        ..CALM
    });
    let calm = levels(&kit, 0.0);
    assert_eq!(calm[0], 1.0);
    assert!(calm[1..].iter().all(|level| *level == 0.0), "{calm:?}");
    let sinking = levels(&kit, struck);
    assert_eq!((sinking[0], sinking[1]), (0.0, 1.0), "{sinking:?}");
    let worst = levels(&kit, 1.0);
    assert!(worst[1..].iter().all(|level| *level == 1.0), "{worst:?}");
    let brawl = levels(&kit, 0.55);
    assert!(brawl[2] > brawl[3] && brawl[3] > brawl[4], "{brawl:?}");
}

/// A match's music, its sound made as time goes on: what times it is the mixer's clock.
struct Played {
    kit: SoundKit,
    ctl: Controller,
    mix: Mixer,
    clips: Clips,
    music: Music,
}

const FRAME: f32 = 1.0 / 50.0;

impl Played {
    fn new() -> Played {
        let kit = kit();
        let (mut ctl, mix, mut clips) = rig(&kit);
        let mut music = Music::new();
        music.play(&mut ctl, &mut clips, &kit, Tune::Match);
        Played {
            kit,
            ctl,
            mix,
            clips,
            music,
        }
    }

    /// The loudest of it.
    fn frame(&mut self, tension: f32) -> f32 {
        let mut out = vec![0.0f32; (RATE as f32 * FRAME) as usize * 2];
        let (ctl, clips) = (&mut self.ctl, &mut self.clips);
        self.music
            .score
            .update(ctl, clips, &self.kit, FRAME, tension);
        self.mix.render(&mut out);
        self.ctl.update();
        out.iter().fold(0.0, |loudest, s| loudest.max(s.abs()))
    }

    fn run(&mut self, seconds: f32, tension: f32) -> Vec<f32> {
        for _ in 0..(seconds / FRAME).round() as usize {
            self.frame(tension);
        }
        self.music.score.levels().to_vec()
    }

    fn moment(&mut self, moment: Moment, within: f32) {
        let (ctl, clips) = (&mut self.ctl, &mut self.clips);
        self.music
            .score
            .moment(ctl, clips, &self.kit, moment, within);
    }
}

#[test]
fn a_layer_moves_on_the_bar_and_goes_slower_than_it_comes() {
    let mut played = Played::new();
    let before = played.run(BAR * 0.8, 1.0);
    assert!(
        before[1..].iter().all(|l| *l == 0.0),
        "not before the bar is out"
    );
    let full = played.run(BAR * 0.4, 1.0);
    assert!(full[1..].iter().all(|l| *l == 1.0), "{full:?}");
    let falling = played.run(BAR, 0.0);
    assert!(
        falling[1..].iter().all(|l| (0.6..0.7).contains(l)),
        "{falling:?}"
    );
    let calm = played.run(BAR * 3.0, 0.0);
    assert!(
        calm[0] == 1.0 && calm[1..].iter().all(|l| *l == 0.0),
        "{calm:?}"
    );
}

#[test]
fn a_tension_that_lasts_is_let_go_but_never_the_worst() {
    let kit = kit();
    let after = |lasting: f32, tension: f32| {
        let layers = kit.music.layers.iter();
        let heard: Vec<f32> = layers.map(|l| heard(l, tension, lasting)).collect();
        heard
    };
    let (soon, late) = (after(0.0, 0.7), after(0.7, 0.7));
    assert!(soon[3] > 0.9 && late[3] < 0.1, "{soon:?} {late:?}");
    assert_eq!(late[1], 1.0, "the deep stays under");
    assert!(after(1.0, 1.0)[1..].iter().all(|l| *l == 1.0));
}

#[test]
fn the_ice_silences_the_layers_and_they_begin_again_after_it() {
    let mut played = Played::new();
    played.run(1.0, 0.0);
    let struck = played.kit.music.moments.struck.clone();
    played.moment(Moment::Struck, struck.blow);
    assert_eq!(played.music.score.sounding(), Some(Moment::Struck));
    played.moment(Moment::Out, 0.0);
    assert_eq!(
        played.music.score.sounding(),
        Some(Moment::Struck),
        "not cut by less"
    );
    let again = struck.again.expect("the layers come back");
    played.run(again - 0.4, 0.2);
    assert_eq!(played.music.score.sounding(), Some(Moment::Struck));
    let back = played.run(0.6, 0.2);
    assert_eq!(played.music.score.sounding(), None);
    assert_eq!(
        (back[0], back[1]),
        (0.0, 1.0),
        "at once, from the first bar: {back:?}"
    );
}

#[test]
fn a_moment_cut_short_sounds_until_the_next_begins_on_its_bar() {
    let mut played = Played::new();
    let hum = |at: u32| 0.1 * (at as f32 * std::f32::consts::TAU / 480.0).sin();
    let long: Vec<f32> = (0..RATE * 6).map(hum).collect();
    let moments = &played.kit.music.moments;
    let files = [&moments.struck.file, &moments.two_left.file].map(String::clone);
    for file in &files {
        let clip = Clip::from_interleaved(1, RATE, &long, RATE);
        played.clips.insert(file, clip);
    }
    let blow = moments.struck.blow;
    played.run(BAR * 1.1, 0.0);
    played.moment(Moment::Struck, blow);
    played.run(1.0, 0.0);
    played.moment(Moment::TwoLeft, 0.0);
    for frame in 0..(BAR * 2.0 / FRAME) as usize {
        let loudest = played.frame(1.0);
        assert!(loudest > 0.01, "silent at frame {frame}: {loudest}");
    }
    assert_eq!(played.music.score.sounding(), Some(Moment::TwoLeft));
    let layers = played.kit.music.layers.len();
    assert_eq!(played.ctl.playing_count(), layers + 1, "the ice's is gone");
}

#[test]
fn the_match_won_ends_the_layers_for_good() {
    let mut played = Played::new();
    played.run(BAR * 2.2, 1.0);
    played.moment(Moment::TwoLeft, 0.0);
    played.moment(Moment::Won, 0.0);
    assert_eq!(played.music.score.sounding(), Some(Moment::Won));
    assert!(played.run(BAR * 6.0, 1.0).is_empty());
    assert_eq!(played.music.current(), Some(Tune::Match), "the menu waits");
    assert_eq!(played.ctl.playing_count(), 0);
}

#[test]
fn the_score_sinks_with_the_listener() {
    let mut played = Played::new();
    played.run(BAR * 1.2, 1.0);
    let mut edge = |hz: Option<f32>| {
        played.music.score.dull(&mut played.ctl, hz);
        let mut out = vec![0.0; RATE as usize * 2];
        played.mix.render(&mut out);
        let steps = out.windows(3).step_by(2).map(|w| (w[2] - w[0]).powi(2));
        steps.sum::<f32>()
    };
    let (open, under, back) = (edge(None), edge(Some(400.0)), edge(None));
    assert!(
        under < open * 0.2 && under < back * 0.2,
        "{open} {under} {back}"
    );
}

/// Loops of one length in whole bars, so that any may sound with any other for a whole match.
#[test]
fn the_layers_are_loops_of_one_length_in_whole_bars() {
    let kit = kit();
    let mut clips = Clips::new(&kit, RATE);
    let mut lengths = std::collections::BTreeSet::new();
    for name in kit.music.layers.iter().map(|layer| &layer.file) {
        let bytes = std::fs::read(kit.path(name).expect("a file")).expect("read");
        if bytes.starts_with(b"version https://git-lfs") {
            eprintln!("{name}: an LFS pointer, not decoded");
            continue;
        }
        let frames = clips.load(name).expect("decoded").frames();
        let bar = (f64::from(BAR) * f64::from(RATE)).round() as usize;
        assert_eq!(frames % bar, 0, "{name}: {frames} frames");
        lengths.insert(frames);
    }
    assert!(lengths.len() <= 1, "{lengths:?}");
}
