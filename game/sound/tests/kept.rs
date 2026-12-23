//! Her engine, her pours, her alarm and the listener's body (ADR 0178).

use std::path::PathBuf;

use glam::Vec3;
use shoal_audio::{mixer, Clip, Controller, Mixer, MixerConfig};
use sound::acoustics::Arrival;
use sound::kept::*;
use sound::player::voice_of;
use sound::rng::Rng;
use sound::{Clips, SoundKit};

const RATE: u32 = 48_000;
const FRAME: f32 = 1.0 / 60.0;

struct Rig {
    kit: SoundKit,
    ctl: Controller,
    mix: Mixer,
    clips: Clips,
    rng: Rng,
    sounds: KeptSounds,
}

impl Rig {
    fn new() -> Rig {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/audio");
        let kit = SoundKit::load(folder).expect("assets/audio/soundkit.json");
        let (ctl, mix) = mixer(MixerConfig {
            sample_rate: RATE,
            max_voices: 64,
            command_capacity: 1024,
        });
        let mut clips = Clips::new(&kit, RATE);
        let tone: Vec<f32> = (0..RATE / 10).map(|i| (i as f32 * 0.05).sin()).collect();
        for name in kit.files.keys() {
            clips.insert(name, Clip::from_interleaved(1, RATE, &tone, RATE));
        }
        Rig {
            kit,
            ctl,
            mix,
            clips,
            rng: Rng::new(3),
            sounds: KeptSounds::default(),
        }
    }

    /// The voices started over the seconds.
    fn run(&mut self, seconds: f32, kept: &Kept) -> usize {
        let mut started = 0;
        let mut out = vec![0.0; (RATE as f32 * FRAME) as usize * 2];
        for _ in 0..(seconds / FRAME) as usize {
            self.ctl.update();
            let before = self.ctl.playing_count();
            self.sounds.update(
                &mut self.ctl,
                &mut self.clips,
                &self.kit,
                &mut self.rng,
                FRAME,
                kept,
            );
            started += self.ctl.playing_count().saturating_sub(before);
            self.mix.render(&mut out);
        }
        self.ctl.update();
        started
    }
}

fn here() -> Arrival {
    Arrival::straight(Vec3::new(2.0, 0.0, 0.0))
}

const FRESH: Body = Body {
    stamina: 1.0,
    warmth: 1.0,
    under: false,
    voice: 1.0,
};

fn body(body: Body) -> Kept<'static> {
    Kept {
        body: Some(body),
        ..Kept::default()
    }
}

#[test]
fn her_engine_runs_down_as_it_drowns_and_starts_again_if_driven() {
    let mut rig = Rig::new();
    let engine = |driven| Kept {
        engine: Some((here(), driven)),
        ..Kept::default()
    };
    assert_eq!(rig.run(1.0, &engine(true)), 1, "one voice");
    assert_eq!(rig.sounds.spin(), 1.0, "under way from the first");
    rig.run(3.0, &engine(false));
    assert!(rig.sounds.spin() > 0.5 && rig.sounds.spin() < 0.8);
    rig.run(8.0, &engine(false));
    assert_eq!(rig.ctl.playing_count(), 0, "stopped");
}

#[test]
fn the_loudest_pours_are_kept_and_one_that_stops_lets_go() {
    let mut rig = Rig::new();
    let mut pours: Vec<Pour> = (0..9)
        .map(|opening| Pour {
            opening,
            heard: here(),
            flow: 0.05 * (opening + 1) as f32,
        })
        .collect();
    loudest_first(&mut pours, Vec3::ZERO);
    assert_eq!(pours[0].opening, 8);
    let kept = Kept {
        pours: &pours,
        ..Kept::default()
    };
    rig.run(0.5, &kept);
    assert_eq!(rig.sounds.pours_kept(), POURS);
    assert_eq!(rig.ctl.playing_count(), POURS);
    rig.run(2.0, &Kept::default());
    assert_eq!(rig.ctl.playing_count(), 0);
}

#[test]
fn water_is_told_from_a_trickle_to_a_torrent() {
    assert_eq!(torrent(0.0), 0.0);
    assert_eq!(torrent(50.0), 1.0);
    assert!(torrent(0.1) < torrent(-1.0), "whichever way it runs");
}

#[test]
fn the_alarm_rings_after_the_strike_and_stops() {
    let mut rig = Rig::new();
    let ringing = |since| Kept {
        alarm: Some((here(), since)),
        ..Kept::default()
    };
    let strokes = rig.run(4.0, &ringing(1.0));
    assert!((9..=13).contains(&strokes), "{strokes}");
    assert_eq!(rig.run(4.0, &ringing(ALARM_RINGS + 1.0)), 0);
}

#[test]
fn a_fresh_body_is_silent_and_a_spent_one_is_heard() {
    let mut rig = Rig::new();
    assert_eq!(rig.run(5.0, &body(FRESH)), 0);
    let spent = Body {
        stamina: 0.0,
        ..FRESH
    };
    assert!(rig.run(6.0, &body(spent)) > 10);
    let (breath, heart) = strain(&spent);
    let (tired, _) = strain(&Body {
        stamina: 0.4,
        ..FRESH
    });
    assert!(breath == 1.0 && heart > 0.0 && tired > 0.0 && tired < breath);
    let (_, freezing) = strain(&Body {
        warmth: 0.05,
        ..FRESH
    });
    assert!(freezing > 0.8, "the cold is in the heart");
}

#[test]
fn a_head_held_under_comes_up_gasping() {
    let mut rig = Rig::new();
    let under = Body {
        under: true,
        ..FRESH
    };
    assert_eq!(rig.run(3.0, &body(under)), 0, "no breath under water");
    assert_eq!(rig.run(0.1, &body(FRESH)), 1, "one gasp");
    rig.run(0.5, &body(under));
    assert_eq!(rig.run(0.1, &body(FRESH)), 0, "a duck under is no strain");
}

#[test]
fn her_steam_blows_off_once_her_engine_stops_and_dies_away() {
    let mut rig = Rig::new();
    let kept = |driven| Kept {
        engine: Some((here(), driven)),
        funnel: Some(here()),
        ..Kept::default()
    };
    rig.run(2.0, &kept(true));
    assert_eq!(rig.sounds.steam(), 0.0, "none while she steams");
    rig.run(4.0, &kept(false));
    let lifted = rig.sounds.steam();
    assert!(lifted > 0.9, "{lifted}");
    rig.run(20.0, &kept(false));
    assert!(rig.sounds.steam() < lifted && rig.sounds.steam() > 0.3);
    rig.run(BLOWS_OFF, &kept(false));
    assert_eq!(rig.sounds.steam(), 0.0);
    assert_eq!(
        rig.ctl.playing_count(),
        0,
        "her engine and her steam both still"
    );
}

#[test]
fn a_fire_is_heard_while_it_burns() {
    let mut rig = Rig::new();
    let fire = |burns| Kept {
        fire: Some((here(), burns)),
        ..Kept::default()
    };
    assert_eq!(rig.run(1.0, &fire(1.0)), 1);
    rig.run(1.0, &fire(0.4));
    assert_eq!(rig.ctl.playing_count(), 1, "the same voice, lower");
    rig.run(2.0, &fire(0.0));
    assert_eq!(rig.ctl.playing_count(), 0, "drowned");
}

#[test]
fn a_straining_rooms_seams_hiss_until_it_bursts() {
    let mut rig = Rig::new();
    let strained = |near| Kept {
        seams: Some((here(), near)),
        ..Kept::default()
    };
    assert_eq!(rig.run(1.0, &strained(0.0)), 1, "from its first groan");
    rig.run(1.0, &strained(1.0));
    assert_eq!(rig.ctl.playing_count(), 1, "the same voice, harder");
    rig.run(2.0, &Kept::default());
    assert_eq!(rig.ctl.playing_count(), 0, "burst");
}

#[test]
fn a_lift_is_heard_while_its_car_is_under_way() {
    let mut rig = Rig::new();
    let winding = |pace| Kept {
        lift: Some((here(), pace)),
        ..Kept::default()
    };
    assert_eq!(rig.run(1.0, &winding(0.2)), 1, "from its first tick");
    rig.run(1.0, &winding(1.0));
    assert_eq!(rig.ctl.playing_count(), 1, "the same voice, faster");
    rig.run(2.0, &Kept::default());
    assert_eq!(rig.ctl.playing_count(), 0, "at its landing");
}

#[test]
fn voices_tell_the_seats_apart() {
    let voices: Vec<f32> = (0..16).map(voice_of).collect();
    assert!(voices.iter().all(|v| (0.75..1.5).contains(v)), "{voices:?}");
    let high = voices.iter().filter(|v| **v > 1.15).count();
    assert!((3..=12).contains(&high), "men and women aboard: {voices:?}");
    let mut told = voices;
    told.sort_by(f32::total_cmp);
    told.dedup();
    assert!(told.len() >= 5, "{told:?}");
}
