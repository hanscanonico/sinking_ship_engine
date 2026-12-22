//! The match as heard, held to the Unity game's SoundTests, MatchAudio and CuePlanner.

use std::path::PathBuf;

use glam::Vec3;
use shoal_audio::{mixer, Bus, Clip, Controller, Mixer, MixerConfig};
use sound::acoustics::Arrival;
use sound::ambience::{Beds, Surroundings};
use sound::bonus::{BonusAboard, BonusSeeker, BonusSounds};
use sound::kept::Kept;
use sound::mix::*;
use sound::music::{Music, Tune};
use sound::player::{is_woman, CuePlayer};
use sound::{Clips, Cue, CueKind, CuePlayed, Ears, Ground, Heard, MatchSound, SoundKit};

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

/// Heard by seat 0: its own sounds, and a match's stings (no seat), in the head.
fn cue(kind: CueKind, seat: Option<usize>) -> Cue {
    Cue {
        kind,
        seat,
        at: Vec3::new(seat.unwrap_or(0) as f32, 0.0, 0.0),
        positional: seat.is_some_and(|seat| seat != 0),
        gain: 1.0,
        on: Ground::Wood,
        heavy: false,
        hz: None,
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
}

/// What is heard again and again has takes enough not to be known by heart.
#[test]
fn what_is_heard_often_has_many_takes() {
    let kit = kit();
    for (kind, takes) in [
        (CueKind::Footstep, 5),
        (CueKind::Impact, 8),
        (CueKind::Whoosh, 6),
        (CueKind::Landing, 4),
        (CueKind::Grunt, 4),
        (CueKind::Hurt, 8),
        (CueKind::Splash, 6),
        (CueKind::Creak, 10),
        (CueKind::Groan, 6),
    ] {
        for ground in [Ground::Wood, Ground::Metal, Ground::Wet] {
            let files = kit.files(kind, ground);
            assert!(files.len() >= takes, "{kind:?} on {ground:?}: {files:?}");
        }
    }
    let steps = |ground| &kit.files(CueKind::Footstep, ground)[0];
    assert_ne!(steps(Ground::Wood), steps(Ground::Metal));
    assert_ne!(steps(Ground::Metal), steps(Ground::Wet));
}

/// Skips files still Git LFS pointers (a checkout without `git lfs pull`).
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
    let takes = kit.files(CueKind::Impact, Ground::Wood).len();
    assert_eq!(seen.len(), takes, "every variant comes up");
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
fn a_woman_has_a_womans_voice_and_a_blow_is_not_an_effort() {
    let kit = kit();
    let mut player = CuePlayer::new(3);
    let mut women = 0;
    for seat in 0..16 {
        women += usize::from(is_woman(seat));
        for kind in [CueKind::Grunt, CueKind::Hurt] {
            let spec = kit.cue(kind);
            let own = if is_woman(seat) {
                &spec.women
            } else {
                &spec.files
            };
            let mut last = String::new();
            for _ in 0..40 {
                let voice = player.voice(&kit, &cue(kind, Some(seat))).unwrap();
                assert!(own.contains(&voice.name), "{seat}: {}", voice.name);
                assert_ne!(voice.name, last, "twice running");
                last = voice.name;
            }
        }
    }
    assert!((3..=12).contains(&women), "men and women aboard: {women}");
    let (effort, hurt) = (kit.cue(CueKind::Grunt), kit.cue(CueKind::Hurt));
    assert!(effort.women.len() >= 6 && hurt.women.len() >= 6);
    let cries = || hurt.files.iter().chain(&hurt.women);
    assert!(cries().all(|cry| !effort.files.contains(cry) && !effort.women.contains(cry)));
}

#[test]
fn level_and_pitch_vary_within_their_give_and_heavy_cues_go_lower_and_louder() {
    let kit = kit();
    let mut player = CuePlayer::new(1);
    let spec = kit.cue(CueKind::Impact).clone();
    let cue = cue(CueKind::Impact, Some(1));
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
    let placed = player.voice(&kit, &cue(CueKind::Fall, Some(4))).unwrap();
    let spatial = placed
        .params
        .spatial
        .expect("another seat's fall is placed");
    assert_eq!(
        (spatial.position, spatial.near, spatial.far),
        (Vec3::new(4.0, 0.0, 0.0), 3.0, 25.0)
    );
    assert_eq!(placed.params.bus, Bus::Sfx);
    assert_eq!(placed.params.priority, kit.cue(CueKind::Fall).priority);
    let own = player.voice(&kit, &cue(CueKind::Fall, Some(0))).unwrap();
    assert!(own.params.spatial.is_none());
    let fall = kit.cue(CueKind::Fall).db;
    assert!(
        (own.level_db - (fall + kit.mix.in_head_db)).abs() <= kit.mix.level_give_db + 1e-4,
        "own sounds sit 6 dB under"
    );
    // A footfall at a stroll is quieter by its gain.
    let soft = Cue {
        gain: 0.5,
        ..cue(CueKind::Fall, Some(4))
    };
    let v = player.voice(&kit, &soft).unwrap();
    assert!((v.level_db - (fall - 6.0206)).abs() <= kit.mix.level_give_db + 1e-3);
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
        shelter: 1.0,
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

#[test]
fn a_blast_close_by_dulls_the_ears_and_they_clear() {
    let mut beds = Beds::new(true);
    let heard = |beds: &mut Beds, stunned: f32| {
        let ears = Surroundings {
            stunned,
            ..Default::default()
        };
        beds.mix(0.5, ears).cue_hz
    };
    let (whole, half) = (heard(&mut beds, 1.0), heard(&mut beds, 0.5));
    assert!((whole - STUNNED_HZ as f32).abs() < 1.0, "{whole}");
    assert!(half > whole * 3.0 && half < OPEN_HZ as f32 / 3.0, "{half}");
    assert_eq!(heard(&mut beds, 0.0), OPEN_HZ as f32);
}

#[test]
fn her_hull_is_heard_deep_in_her_and_the_water_under_it() {
    let mix = |shelter: f32, under: bool| {
        let ears = Surroundings {
            shelter,
            under,
            ..Surroundings::default()
        };
        Beds::new(true).mix(1.0, ears)
    };
    let (deck, hall, hold) = (mix(0.0, false), mix(0.5, false), mix(1.0, false));
    assert_eq!((deck.hull, deck.under), (0.0, 0.0));
    assert!(0.0 < hall.hull && hall.hull < hold.hull);
    let sunk = mix(1.0, true);
    assert!(sunk.hull == 0.0 && sunk.under > 0.0, "{sunk:?}");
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
    assert_eq!(ctl.playing_count(), 6, "sea, wind, rush, lap, hull, under");
    let mut bed_mix = sound.update(
        &mut ctl,
        &mut clips,
        &kit,
        0.016,
        Heard {
            surroundings: Surroundings::default(),
            aboard: &[],
            sought: None,
            kept: Kept::default(),
        },
    );
    assert!(bed_mix.sea > 0.0 && bed_mix.wind > 0.0);
    pull(&mut mix, 2048);
    let shoved = Cue {
        heavy: true,
        ..cue(CueKind::Impact, Some(3))
    };
    let footfall = Cue {
        gain: 0.8,
        on: Ground::Wet,
        ..cue(CueKind::Footstep, Some(0))
    };
    for heard in [shoved, footfall] {
        let played = sound.play_cue(&mut ctl, &mut clips, &kit, &heard);
        assert!(matches!(played, CuePlayed::Sounded(_)), "{played:?}");
    }
    let out = pull(&mut mix, 1024);
    assert!(out.iter().any(|s| s.abs() > 0.01), "heard");
    // Two bonuses aboard hum; one taken stops humming.
    let aboard = [
        BonusAboard {
            spot: 1,
            heard: Arrival::straight(Vec3::new(2.0, 0.0, 0.0)),
            away: 1.0,
        },
        BonusAboard {
            spot: 4,
            heard: Arrival::straight(Vec3::new(9.0, 0.0, 0.0)),
            away: 1.0,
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
            kept: Kept::default(),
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
            kept: Kept::default(),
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
                kept: Kept::default(),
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
fn the_menus_piece_and_a_matchs_score_give_way_to_each_other() {
    let kit = kit();
    let (mut ctl, mut mix, mut clips) = rig(&kit);
    let mut music = Music::new();
    for _ in 0..2 {
        music.play(&mut ctl, &mut clips, &kit, Tune::Menu);
        pull(&mut mix, 4_800);
        assert_eq!(ctl.playing_count(), 1, "the same piece carries on");
    }
    let layers = kit.music.layers.len();
    music.play(&mut ctl, &mut clips, &kit, Tune::Match);
    assert_eq!(music.current(), Some(Tune::Match));
    assert_eq!(ctl.playing_count(), 1 + layers, "one fades under the other");
    pull(&mut mix, 96_000);
    ctl.update();
    assert_eq!(ctl.playing_count(), layers);
    music.play(&mut ctl, &mut clips, &kit, Tune::Menu);
    pull(&mut mix, 96_000);
    ctl.update();
    assert_eq!(ctl.playing_count(), 1, "and back");
}

#[test]
fn a_films_acts_follow_each_other_and_are_cut_dead() {
    let kit = kit();
    let (mut ctl, mut mix, mut clips) = rig(&kit);
    let mut music = Music::new();
    music.play(&mut ctl, &mut clips, &kit, Tune::Match);
    let (first, second) = {
        let mut acts = kit.music.film.iter().filter(|(_, act)| act.loops);
        let looped = acts.next().expect("an act that loops").0.clone();
        let other = kit.music.film.keys().find(|name| **name != looped);
        (looped, other.expect("another").clone())
    };
    let mut act = |ctl: &mut Controller, clips: &mut Clips, name: Option<&str>| {
        music.act(ctl, clips, &kit, name).expect("in the kit");
    };
    act(&mut ctl, &mut clips, Some(&first));
    pull(&mut mix, 48_000);
    ctl.update();
    assert_eq!(ctl.playing_count(), 1, "alone, and it loops");
    act(&mut ctl, &mut clips, Some(&second));
    act(&mut ctl, &mut clips, None);
    pull(&mut mix, 24_000);
    ctl.update();
    assert_eq!(ctl.playing_count(), 0);
    assert!(music
        .act(&mut ctl, &mut clips, &kit, Some("no such act"))
        .is_err());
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
            heard: Arrival::straight(Vec3::ZERO),
            away: 1.0,
        },
        BonusAboard {
            spot: 2,
            heard: Arrival::straight(Vec3::X),
            away: 1.0,
        },
    ];
    bonuses.keep_humming(&mut ctl, &mut clips, &kit, &aboard);
    bonuses.keep_humming(&mut ctl, &mut clips, &kit, &aboard);
    assert_eq!(bonuses.humming(), 2);
    assert_eq!(ctl.playing_count(), 2, "the same voices kept");
    let mut walked_off = aboard;
    walked_off[1].away = 40.0;
    bonuses.keep_humming(&mut ctl, &mut clips, &kit, &walked_off);
    assert_eq!(bonuses.humming(), 1, "one out of earshot holds no voice");
    bonuses.keep_humming(&mut ctl, &mut clips, &kit, &[]);
    assert_eq!(bonuses.humming(), 0);
}

#[test]
fn a_full_shove_has_weight_and_draws_one_cry_at_a_time() {
    let kit = kit();
    let (mut ctl, _mix, mut clips) = rig(&kit);
    let ears = Ears {
        listener_seat: Some(0),
        local_seat: Some(0),
    };
    let mut sound = MatchSound::start(&mut ctl, &mut clips, &kit, false, ears, 5);
    let mut voices = |heavy| {
        let before = ctl.playing_count();
        let blow = Cue {
            heavy,
            ..cue(CueKind::Impact, Some(2))
        };
        sound.play_cue(&mut ctl, &mut clips, &kit, &blow);
        ctl.playing_count() - before
    };
    let full = voices(true);
    assert!(
        (2..=3).contains(&full),
        "the blow, its weight, a cry: {full}"
    );
    let mut cries = full - 2;
    for _ in 0..12 {
        cries += voices(true) - 2;
    }
    assert_eq!(cries, 1, "one cry, however many blows");
    assert_eq!(voices(false), 1, "a light shove has no weight under it");
}
