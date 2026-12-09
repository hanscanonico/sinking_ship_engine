//! The match as heard, held to the Unity game's SoundTests and to what its MatchAudio,
//! CuePlanner, SoundBank and MusicPlayer do.

use std::path::PathBuf;

use glam::Vec3;
use shoal_audio::{mixer, Bus, Clip, Controller, Mixer, MixerConfig};
use sound::ambience::{Beds, Surroundings};
use sound::bonus::{BonusAboard, BonusSeeker, BonusSounds};
use sound::events::Gait;
use sound::events::{cues_of, landing_gain, tuning, HullStrain, Strides};
use sound::mix::*;
use sound::music::{Music, Tune};
use sound::player::CuePlayer;
use sound::{
    plan, Body, Clips, Cue, CueKind, Ears, Ground, Heard, MatchSound, SoundEvent, SoundKit,
};

const RATE: u32 = 48_000;

fn audio_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/audio")
}

fn kit() -> SoundKit {
    SoundKit::load(audio_dir()).expect("assets/audio/soundkit.json")
}

/// A mixer and clips standing in for every sound: short tones, so nothing is decoded.
fn rig(kit: &SoundKit) -> (Controller, Mixer, Clips) {
    let (ctl, mix) = mixer(MixerConfig {
        sample_rate: RATE,
        max_voices: 64,
        command_capacity: 1024,
    });
    let mut clips = Clips::new(kit, RATE);
    let tone: Vec<f32> = (0..RATE / 2)
        .map(|i| (i as f32 * 0.05).sin() * 0.5)
        .collect();
    for name in kit.files.keys() {
        clips.insert(name, Clip::from_interleaved(1, RATE, &tone, RATE));
    }
    (ctl, mix, clips)
}

fn pull(mix: &mut Mixer, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames * 2];
    mix.render(&mut out);
    out
}

fn body(seat: usize) -> Body {
    Body {
        seat,
        at: Vec3::new(seat as f32, 0.0, 0.0),
    }
}

// ---- AmbienceMix (SoundTests) ----

#[test]
fn the_sea_quietens_and_dulls_with_height() {
    assert_eq!(sea_db(0.0), SEA_NEAR_DB);
    assert_eq!(sea_db(100.0), SEA_FAR_DB);
    assert!((sea_cutoff_hz(0.0) - SEA_NEAR_HZ).abs() < 1e-6);
    assert!((sea_cutoff_hz(SEA_FAR_M) - SEA_FAR_HZ).abs() < 1e-6);
}

#[test]
fn the_wind_drops_indoors_and_under_the_sea() {
    let open = wind_db(12.0, 0.0, false);
    assert_eq!(open, WIND_HIGH_DB);
    assert_eq!(wind_db(12.0, 1.0, false), open + ENCLOSED_WIND_DB);
    assert_eq!(wind_db(12.0, 0.0, true), open + UNDER_WIND_DB);
    assert!((outside_cutoff_hz(1.0, false) - ENCLOSED_HZ).abs() < 1e-6);
    assert_eq!(outside_cutoff_hz(0.0, true), UNDER_HZ);
}

#[test]
fn the_rush_follows_her_pace() {
    assert_eq!(rush_db(0.0, 0.0), SILENT_DB);
    assert!((rush_db(RUSH_FULL_RATE, 0.0) - RUSH_FULL_DB).abs() < 1e-9);
    assert_eq!(cell_rush_db(0.0, false), SILENT_DB);
    assert!((lap_level_db(0.5, false) - LAP_DB).abs() < 1e-9);
    assert_eq!(lap_level_db(0.5, true), SILENT_DB);
}

// ---- BonusSeeker (SoundTests) ----

#[test]
fn the_ping_quickens_as_the_bonus_nears() {
    assert!((BonusSeeker::interval(sound::bonus::RANGE) - sound::bonus::SLOWEST).abs() < 1e-9);
    assert!((BonusSeeker::interval(0.5) - sound::bonus::QUICKEST).abs() < 1e-9);
    assert!((BonusSeeker::pitch(0.5) - sound::bonus::HIGHEST).abs() < 1e-9);
    let mut seeker = BonusSeeker::default();
    assert!(!seeker.ping(0.01, f64::INFINITY), "nothing sought");
    assert!(seeker.ping(0.01, 1.0), "the first ping comes at once");
    assert!(
        !seeker.ping(0.01, 1.0),
        "and the next only after the interval"
    );
}

// ---- The kit (SoundTests.EverySoundTheBankNamesIsAFileOfTheGame) ----

#[test]
fn every_sound_the_kit_names_is_a_file_of_the_game() {
    let kit = kit();
    for name in kit.all_names() {
        let path = kit
            .path(&name)
            .unwrap_or_else(|| panic!("{name} is not in the kit's files"));
        assert!(path.is_file(), "{name}: {}", path.display());
    }
    for (name, file) in &kit.files {
        assert!(kit.root.join(file).is_file(), "{name}: {file}");
    }
    // And every sound file in assets/audio is in the kit.
    let mut on_disk = 0;
    for folder in std::fs::read_dir(audio_dir())
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
    {
        for file in std::fs::read_dir(folder.path()).unwrap().flatten() {
            let name = format!(
                "{}/{}",
                folder.file_name().to_string_lossy(),
                file.path().file_stem().unwrap().to_string_lossy()
            );
            assert!(
                kit.files.contains_key(&name),
                "{name} is on disk but not in soundkit.json"
            );
            on_disk += 1;
        }
    }
    assert_eq!(on_disk, kit.files.len());
    assert_eq!(kit.files.len(), 68, "SoundKit.asset names 68 sounds");
}

#[test]
fn the_kit_carries_soundbanks_numbers() {
    let kit = kit();
    let groan = kit.cue(CueKind::Groan);
    assert_eq!(
        (groan.db, groan.near, groan.far, groan.pitch),
        (-1.0, 25.0, 150.0, 1.0)
    );
    assert_eq!(kit.cue(CueKind::LossSting).pitch, 0.75);
    assert_eq!(kit.cue(CueKind::Holed).pitch, 0.4);
    assert_eq!(kit.files(CueKind::Footstep, Ground::Wet).len(), 4);
    assert_eq!(
        kit.files(CueKind::Landing, Ground::Metal)[2],
        "brawl/land_metal_2"
    );
    assert_eq!(
        kit.files(CueKind::Grab, Ground::Wood),
        ["steps/wood_0", "steps/wood_2", "steps/wood_4"]
    );
    assert_eq!(
        (
            kit.music.menu_db,
            kit.music.match_db,
            kit.music.fade_seconds
        ),
        (-8.0, -16.0, 1.5)
    );
    assert_eq!(kit.ui.db, -10.0);
}

/// Every sound decodes (hound for WAV, lewton for Ogg Vorbis) — skipped for files that are
/// still Git LFS pointers (a checkout without `git lfs pull`).
#[test]
fn every_sound_decodes() {
    let kit = kit();
    let mut decoded = 0;
    for (name, file) in &kit.files {
        let path = kit.root.join(file);
        let bytes = std::fs::read(&path).unwrap();
        if bytes.starts_with(b"version https://git-lfs") {
            eprintln!("{name}: an LFS pointer, not decoded");
            continue;
        }
        let clip = Clip::decode(&bytes, RATE).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(clip.duration() > 0.05, "{name}");
        decoded += 1;
    }
    eprintln!("{decoded} of {} sounds decoded", kit.files.len());
}

// ---- Events to cues (CuePlanner.FromEvent and its snapshot passes) ----

fn kinds(events: &[SoundEvent], ears: Ears) -> Vec<CueKind> {
    plan(events, ears).iter().map(|c| c.kind).collect()
}

#[test]
fn each_event_sounds_as_cueplanner_has_it() {
    let ears = Ears::default();
    let at = Vec3::new(5.0, 1.0, 2.0);
    let b = body(3);
    let table: Vec<(SoundEvent, Vec<CueKind>)> = vec![
        (
            SoundEvent::ShoveLanded {
                target: b,
                heavy: false,
            },
            vec![CueKind::Impact],
        ),
        (SoundEvent::Vaulted(b), vec![CueKind::Vault]),
        (SoundEvent::Fell(b), vec![CueKind::Fall]),
        (
            SoundEvent::Landed {
                body: b,
                stagger_ticks: 0,
                ground: Ground::Metal,
            },
            vec![CueKind::Landing],
        ),
        (SoundEvent::EnteredWater(b), vec![CueKind::Splash]),
        (
            SoundEvent::ClimbedOut(b),
            vec![CueKind::Landing, CueKind::Splash],
        ),
        (SoundEvent::PropHit(b), vec![CueKind::Thud]),
        (SoundEvent::Bowled(b), vec![CueKind::Impact]),
        (SoundEvent::PropGrabbed(b), vec![CueKind::Grab]),
        (SoundEvent::PropLetGo(b), vec![CueKind::Grab]),
        (SoundEvent::KnockedLoose(b), vec![CueKind::Grab]),
        (SoundEvent::BonusTaken(b), vec![CueKind::BonusTaken]),
        (
            SoundEvent::DoubleLifeSpent(b),
            vec![CueKind::DoubleLifeSpent],
        ),
        (SoundEvent::RailingBroke { at }, vec![CueKind::Crack]),
        (SoundEvent::KnockedBackIn(b), vec![CueKind::Splash]),
        (
            SoundEvent::MatchEnded { winner: Some(3) },
            vec![CueKind::LossSting],
        ),
        (SoundEvent::ShipLurching { at }, vec![CueKind::Horn]),
        (
            SoundEvent::Holed {
                gash: at,
                keel: Vec3::ZERO,
            },
            vec![CueKind::Holed, CueKind::Groan],
        ),
        (
            SoundEvent::FunnelStraining { top: at },
            vec![CueKind::Creak],
        ),
        (SoundEvent::FunnelFalling { top: at }, vec![CueKind::Groan]),
        (SoundEvent::OpeningGaveWay { at }, vec![CueKind::Crack]),
        (SoundEvent::KnockedDown(b), vec![CueKind::Impact]),
        (
            SoundEvent::PlatformCollapsing { at },
            vec![CueKind::Collapse],
        ),
        (
            SoundEvent::PlatformCollapsed { at },
            vec![CueKind::Collapse],
        ),
        (SoundEvent::HullStressed { under: at }, vec![CueKind::Creak]),
        (SoundEvent::HullHinging { under: at }, vec![CueKind::Groan]),
        (
            SoundEvent::HullParted {
                under: at,
                deck: at,
            },
            vec![CueKind::Collapse, CueKind::Groan],
        ),
        (SoundEvent::Grounded { low_end: at }, vec![CueKind::Groan]),
        (
            SoundEvent::PlungeBegan { low_end: at },
            vec![CueKind::Groan],
        ),
        (SoundEvent::ShoveWindup(b), vec![CueKind::Grunt]),
        (
            SoundEvent::ShoveThrown {
                body: b,
                heavy: true,
            },
            vec![CueKind::Whoosh],
        ),
        (SoundEvent::Jumped(b), vec![CueKind::Grunt]),
        (
            SoundEvent::Footfall {
                body: b,
                gain: 1.0,
                ground: Ground::Wood,
            },
            vec![CueKind::Footstep],
        ),
        (SoundEvent::Stroke(b), vec![CueKind::Stroke]),
        (
            SoundEvent::CrateScraped { at, gain: 0.5 },
            vec![CueKind::Scrape],
        ),
        (
            SoundEvent::CrateThudded { at, gain: 0.5 },
            vec![CueKind::Thud],
        ),
        (
            SoundEvent::CrateSplashed {
                at,
                gain: tuning::AFLOAT_GAIN,
            },
            vec![CueKind::Splash],
        ),
        (SoundEvent::HullCreak { at }, vec![CueKind::Creak]),
        (SoundEvent::HullGroan { at }, vec![CueKind::Groan]),
        (SoundEvent::Flooding { at }, vec![CueKind::Flood]),
        (SoundEvent::Pouring { at }, vec![CueKind::Pour]),
    ];
    for (event, want) in table {
        assert_eq!(kinds(&[event], ears), want, "{event:?}");
    }
}

#[test]
fn heavy_and_soft_events_carry_their_weight() {
    let ears = Ears::default();
    let b = body(1);
    let one = |e: SoundEvent| plan(&[e], ears);
    assert!(
        one(SoundEvent::ShoveLanded {
            target: b,
            heavy: true
        })[0]
            .heavy
    );
    assert!(
        !one(SoundEvent::ShoveLanded {
            target: b,
            heavy: false
        })[0]
            .heavy
    );
    for heavy in [
        SoundEvent::PropHit(b),
        SoundEvent::KnockedBackIn(b),
        SoundEvent::KnockedDown(b),
        SoundEvent::OpeningGaveWay { at: Vec3::ZERO },
        SoundEvent::Grounded {
            low_end: Vec3::ZERO,
        },
    ] {
        assert!(one(heavy)[0].heavy, "{heavy:?}");
    }
    assert_eq!(
        one(SoundEvent::PlatformCollapsing { at: Vec3::ZERO })[0].gain,
        tuning::COLLAPSING_GAIN
    );
    assert_eq!(one(SoundEvent::Jumped(b))[0].gain, tuning::JUMP_EFFORT);
    let climbed = one(SoundEvent::ClimbedOut(b));
    assert_eq!(
        (climbed[0].gain, climbed[0].on),
        (tuning::LANDING_SOFT, Ground::Wet)
    );
    assert_eq!(climbed[1].gain, tuning::CLIMB_OUT_SPLASH);
    let landed = one(SoundEvent::Landed {
        body: b,
        stagger_ticks: 6,
        ground: Ground::Metal,
    });
    assert_eq!(landed[0].on, Ground::Metal);
    assert!(
        (landed[0].gain - (tuning::LANDING_SOFT + (1.0 - tuning::LANDING_SOFT) * 0.5)).abs() < 1e-6
    );
    assert_eq!(landing_gain(40), 1.0);
    // HullParted: the tearing from the deck over the cut, the groan from under it.
    let parted = one(SoundEvent::HullParted {
        under: Vec3::Y,
        deck: Vec3::X,
    });
    assert_eq!((parted[0].at, parted[1].at), (Vec3::X, Vec3::Y));
}

#[test]
fn a_seats_own_sounds_are_in_its_head_and_the_rest_placed() {
    let ears = Ears {
        listener_seat: Some(2),
        local_seat: Some(2),
    };
    let mine = plan(&[SoundEvent::Fell(body(2))], ears)[0];
    let theirs = plan(&[SoundEvent::Fell(body(5))], ears)[0];
    assert!(!mine.positional && mine.seat == Some(2));
    assert!(theirs.positional && theirs.at == body(5).at);
    // An observer hears everyone from where they are (SoundTests.APlayedMatchIsHeard).
    let observer = plan(
        &[SoundEvent::Fell(body(2)), SoundEvent::ShoveWindup(body(0))],
        Ears::default(),
    );
    assert!(observer.iter().all(|c| c.positional));
    // The ship's sounds are always placed; the stings never.
    assert!(plan(&[SoundEvent::ShipLurching { at: Vec3::ZERO }], ears)[0].positional);
    assert!(!plan(&[SoundEvent::MatchEnded { winner: Some(2) }], ears)[0].positional);
}

#[test]
fn the_bell_rings_for_the_local_winner_and_tolls_otherwise() {
    let ears = Ears {
        listener_seat: Some(0),
        local_seat: Some(0),
    };
    assert_eq!(
        kinds(&[SoundEvent::MatchEnded { winner: Some(0) }], ears),
        [CueKind::WinSting]
    );
    assert_eq!(
        kinds(&[SoundEvent::MatchEnded { winner: Some(4) }], ears),
        [CueKind::LossSting]
    );
    assert_eq!(
        kinds(&[SoundEvent::MatchEnded { winner: None }], ears),
        [CueKind::LossSting]
    );
    assert_eq!(
        kinds(&[SoundEvent::MatchEnded { winner: None }], Ears::default()),
        [CueKind::LossSting]
    );
}

#[test]
fn strides_fall_once_a_stride_and_hull_strain_creaks_before_it_groans() {
    let mut strides = Strides::default();
    let dt = 1.0 / 30.0;
    let mut falls = 0;
    for _ in 0..30 {
        falls += usize::from(strides.step(0, Gait::Walking { stride: 0.75 }, 3.0, dt));
    }
    assert_eq!(
        falls, 4,
        "3 m in a second at 0.75 m a stride, starting half through one"
    );
    assert!(!strides.step(0, Gait::HitStop, 3.0, dt));
    assert!(!strides.step(0, Gait::Still, 3.0, dt));
    let mut strain = HullStrain::default();
    let mut creaks = 0;
    let mut groans = 0;
    for _ in 0..100 {
        let (c, g) = strain.add(HullStrain::strain(0.05, 0.0, 0.0));
        creaks += usize::from(c);
        groans += usize::from(g);
    }
    assert_eq!((creaks, groans), (5, 1));
}

// ---- Cues to voices (MatchAudio.Play, .Pick) ----

#[test]
fn a_kind_never_plays_the_same_file_twice_running() {
    let kit = kit();
    let mut player = CuePlayer::new(7);
    let mut last = String::new();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..200 {
        let file = player.pick(&kit, CueKind::Impact, Ground::Wood).unwrap();
        assert_ne!(file, last);
        seen.insert(file.clone());
        last = file;
    }
    assert_eq!(seen.len(), 5, "every variant comes up");
    assert_eq!(
        player.pick(&kit, CueKind::Horn, Ground::Wood).unwrap(),
        "ship/horn"
    );
    assert_eq!(
        player.pick(&kit, CueKind::Horn, Ground::Wood).unwrap(),
        "ship/horn",
        "a kind of one file repeats it"
    );
}

#[test]
fn level_and_pitch_vary_within_their_give_and_heavy_cues_go_lower_and_louder() {
    let kit = kit();
    let mut player = CuePlayer::new(1);
    let spec = kit.cue(CueKind::Impact).clone();
    let cue = plan(
        &[SoundEvent::ShoveLanded {
            target: body(1),
            heavy: false,
        }],
        Ears::default(),
    )[0];
    let heavy = Cue { heavy: true, ..cue };
    for _ in 0..100 {
        let v = player.voice(&kit, &cue).unwrap();
        assert!((v.level_db - spec.db).abs() <= kit.mix.level_give_db + 1e-4);
        assert!((v.params.pitch / spec.pitch - 1.0).abs() <= kit.mix.pitch_give + 1e-4);
        let h = player.voice(&kit, &heavy).unwrap();
        assert!((h.level_db - spec.db - kit.mix.heavy_db).abs() <= kit.mix.level_give_db + 1e-4);
        assert!(
            (h.params.pitch / (spec.pitch * kit.mix.heavy_pitch) - 1.0).abs()
                <= kit.mix.pitch_give + 1e-4
        );
    }
}

#[test]
fn a_cue_becomes_a_placed_or_in_head_voice() {
    let kit = kit();
    let mut player = CuePlayer::new(3);
    let ears = Ears {
        listener_seat: Some(0),
        local_seat: Some(0),
    };
    let placed = player
        .voice(&kit, &plan(&[SoundEvent::Fell(body(4))], ears)[0])
        .unwrap();
    let spatial = placed
        .params
        .spatial
        .expect("another seat's fall is placed");
    assert_eq!(
        (spatial.position, spatial.near, spatial.far),
        (body(4).at, 3.0, 25.0)
    );
    assert_eq!(placed.params.bus, Bus::Sfx);
    assert_eq!(placed.params.priority, kit.cue(CueKind::Fall).priority);
    let own = player
        .voice(&kit, &plan(&[SoundEvent::Fell(body(0))], ears)[0])
        .unwrap();
    assert!(own.params.spatial.is_none());
    let fall = kit.cue(CueKind::Fall).db;
    assert!(
        (own.level_db - (fall + kit.mix.in_head_db)).abs() <= kit.mix.level_give_db + 1e-4,
        "own sounds sit 6 dB under"
    );
    // A footfall at a stroll is quieter by its gain.
    let soft = Cue {
        gain: 0.5,
        ..plan(&[SoundEvent::Fell(body(4))], ears)[0]
    };
    let v = player.voice(&kit, &soft).unwrap();
    assert!((v.level_db - (fall - 6.0206)).abs() <= kit.mix.level_give_db + 1e-3);
    // The stings' far is raised to 1.5 × near, as Voice.Carry did — but they play in the head anyway.
    let sting = player
        .voice(
            &kit,
            &plan(&[SoundEvent::MatchEnded { winner: Some(0) }], ears)[0],
        )
        .unwrap();
    assert!(sting.params.spatial.is_none());
    assert_eq!(sting.name, "ship/bell");
    let loss = player
        .voice(
            &kit,
            &plan(&[SoundEvent::MatchEnded { winner: Some(1) }], ears)[0],
        )
        .unwrap();
    assert!(
        loss.params.pitch < 0.75 * 1.081 && loss.params.pitch > 0.75 * 0.919,
        "the knell, a fourth lower"
    );
}

// ---- The beds (MatchAudio.LateUpdate) ----

#[test]
fn the_beds_follow_the_ears() {
    let mut beds = Beds::new(true);
    let deck = Surroundings {
        above_sea: 6.0,
        ..Default::default()
    };
    let open = beds.mix(0.016, deck);
    assert_eq!(open.rush, 0.0, "she is not settling");
    assert_eq!(open.lap, 0.0);
    assert_eq!(open.cue_hz, OPEN_HZ as f32);
    // Stepping indoors takes ENCLOSE_SECONDS to muffle the outside.
    let inside = Surroundings {
        enclosed: true,
        ..deck
    };
    let half = beds.mix(0.125, inside);
    assert!(half.wind_hz < open.wind_hz && half.wind_hz > ENCLOSED_HZ as f32 + 1.0);
    let full = beds.mix(0.2, inside);
    assert!((full.wind_hz - ENCLOSED_HZ as f32).abs() < 0.5);
    // Under, the cues dull to UNDER_CUE_HZ over UNDER_SECONDS, evenly in octaves.
    let under = Surroundings {
        under: true,
        above_sea: -0.5,
        ..deck
    };
    let going = beds.mix(0.075, under);
    let octaves = (OPEN_HZ / UNDER_CUE_HZ).log2();
    assert!(
        ((OPEN_HZ / going.cue_hz as f64).log2() - octaves / 2.0).abs() < 0.01,
        "half way in octaves: {}",
        going.cue_hz
    );
    let gone = beds.mix(0.1, under);
    assert!((gone.cue_hz - UNDER_CUE_HZ as f32).abs() < 0.5);
    assert_eq!(gone.wind_hz, UNDER_HZ as f32);
    // Sinking fast and a flooding cell bring the rush and the lap in.
    let flooding = Surroundings {
        sink_rate: 0.15,
        cell_depth: 0.5,
        above_sea: 0.0,
        ..Default::default()
    };
    let mix = beds.mix(0.016, flooding);
    assert!((mix.rush - db_to_gain(RUSH_FULL_DB as f32)).abs() < 1e-4);
    assert!((mix.lap - db_to_gain(LAP_DB as f32)).abs() < 1e-4);
    // The menu has only the sea and the wind.
    assert_eq!(Beds::new(false).mix(0.016, flooding).rush, 0.0);
}

// ---- The whole: voices actually sounding through the mixer ----

#[test]
fn a_match_is_heard_through_the_mixer() {
    let kit = kit();
    let (mut ctl, mut mix, mut clips) = rig(&kit);
    let ears = Ears {
        listener_seat: Some(0),
        local_seat: Some(0),
    };
    let mut sound = MatchSound::start(&mut ctl, &mut clips, &kit, true, ears, 11);
    assert_eq!(ctl.playing_count(), 4, "sea, wind, rush, lap");
    let mut bed_mix = sound.update(
        &mut ctl,
        &mut clips,
        &kit,
        0.016,
        Heard {
            surroundings: Surroundings::default(),
            aboard: &[],
            sought: None,
        },
    );
    assert!(bed_mix.sea > 0.0 && bed_mix.wind > 0.0);
    pull(&mut mix, 2048);
    let played = sound.on_events(
        &mut ctl,
        &mut clips,
        &kit,
        &[
            SoundEvent::ShoveLanded {
                target: body(3),
                heavy: true,
            },
            SoundEvent::Footfall {
                body: body(0),
                gain: 0.8,
                ground: Ground::Wet,
            },
        ],
    );
    assert_eq!(played, 2);
    let out = pull(&mut mix, 1024);
    assert!(out.iter().any(|s| s.abs() > 0.01), "heard");
    // Two bonuses aboard hum; one taken stops humming.
    let aboard = [
        BonusAboard {
            spot: 1,
            at: Vec3::new(2.0, 0.0, 0.0),
        },
        BonusAboard {
            spot: 4,
            at: Vec3::new(9.0, 0.0, 0.0),
        },
    ];
    sound.update(
        &mut ctl,
        &mut clips,
        &kit,
        0.016,
        Heard {
            surroundings: Surroundings::default(),
            aboard: &aboard,
            sought: Some((Vec3::new(2.0, 0.0, 0.0), 2.0)),
        },
    );
    let before = ctl.playing_count();
    sound.update(
        &mut ctl,
        &mut clips,
        &kit,
        0.016,
        Heard {
            surroundings: Surroundings::default(),
            aboard: &aboard[..1],
            sought: Some((Vec3::new(2.0, 0.0, 0.0), 2.0)),
        },
    );
    pull(&mut mix, 4096);
    ctl.update();
    assert!(ctl.playing_count() < before);
    // Under water every placed cue is muffled.
    for _ in 0..20 {
        bed_mix = sound.update(
            &mut ctl,
            &mut clips,
            &kit,
            0.016,
            Heard {
                surroundings: Surroundings {
                    under: true,
                    ..Default::default()
                },
                aboard: &[],
                sought: None,
            },
        );
    }
    assert!((bed_mix.cue_hz - UNDER_CUE_HZ as f32).abs() < 1.0);
    sound.stop(&mut ctl);
    pull(&mut mix, 48_000);
    ctl.update();
    assert_eq!(ctl.playing_count(), 0, "all faded out");
}

#[test]
fn the_tunes_crossfade_and_the_same_tune_carries_on() {
    let kit = kit();
    let (mut ctl, mut mix, mut clips) = rig(&kit);
    let mut music = Music::new();
    let menu = music.play(&mut ctl, &mut clips, &kit, Tune::Menu).unwrap();
    pull(&mut mix, 4800);
    assert_eq!(
        music.play(&mut ctl, &mut clips, &kit, Tune::Menu),
        Some(menu),
        "the menu's tune carries on"
    );
    let matched = music.play(&mut ctl, &mut clips, &kit, Tune::Match).unwrap();
    assert_ne!(matched, menu);
    assert_eq!(music.current(), Some("music/iridescent_deep"));
    // The menu's tune at -8 dB fades out in 0.4 × 1.5 s.
    pull(&mut mix, 48_000);
    ctl.update();
    assert!(!ctl.is_playing(menu) && ctl.is_playing(matched));
    let mut out = vec![0.0f32; 2048];
    mix.render(&mut out);
    let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        peak > 0.0 && peak <= db_to_gain(-16.0) * 0.5 + 1e-3,
        "the match's tune at -16 dB: {peak}"
    );
}

#[test]
fn ui_sounds_tick_and_click() {
    let kit = kit();
    assert_eq!(
        sound::ui::sound_of(&kit, sound::ui::UiEvent::Selected),
        "ui/select"
    );
    assert_eq!(
        sound::ui::sound_of(&kit, sound::ui::UiEvent::Pressed),
        "ui/click"
    );
    let (mut ctl, mut mix, mut clips) = rig(&kit);
    let v = sound::ui::play(&mut ctl, &mut clips, &kit, sound::ui::UiEvent::Pressed).unwrap();
    assert!(ctl.is_playing(v));
    let out = pull(&mut mix, 512);
    assert!(out.iter().any(|s| s.abs() > 0.0));
}

#[test]
fn hums_follow_their_bonus() {
    let kit = kit();
    let (mut ctl, _mix, mut clips) = rig(&kit);
    let mut bonuses = BonusSounds::new();
    let aboard = [
        BonusAboard {
            spot: 0,
            at: Vec3::ZERO,
        },
        BonusAboard {
            spot: 2,
            at: Vec3::X,
        },
    ];
    bonuses.keep_humming(&mut ctl, &mut clips, &kit, &aboard);
    bonuses.keep_humming(&mut ctl, &mut clips, &kit, &aboard);
    assert_eq!(bonuses.humming(), 2);
    assert_eq!(ctl.playing_count(), 2, "the same voices kept");
    bonuses.keep_humming(&mut ctl, &mut clips, &kit, &[]);
    assert_eq!(bonuses.humming(), 0);
}

#[test]
fn cues_of_appends() {
    let mut cues = Vec::new();
    cues_of(&SoundEvent::Fell(body(1)), Ears::default(), &mut cues);
    cues_of(&SoundEvent::ClimbedOut(body(1)), Ears::default(), &mut cues);
    assert_eq!(cues.len(), 3);
}
