use super::hearing::{Past, MAX_PENDING};
use super::*;
use crate::match_loop::MatchLoop;
use crate::recorded::Recorded;
use crate::view;
use crate::wish::Wish;
use drawing::sound_cue::SoundCue;
use sim::match_args::{MatchArgs, RunMatch};
use sim::ship_pose::ShipPose;
use sim::ticks::Ticks;
use sound::score::Moment;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

const RATE: u32 = 48_000;

/// A kit decoded is some 200 MB, twice that while it is read, and the tests run side by side.
pub fn read_once(rate: u32) -> Result<Loaded, String> {
    static READ: Mutex<Vec<(u32, Loaded)>> = Mutex::new(Vec::new());
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, loaded)) = read.iter().find(|(at, _)| *at == rate) {
        return Ok(loaded.clone());
    }
    let loaded = Loaded::read(rate)?;
    read.push((rate, loaded.clone()));
    Ok(loaded)
}

/// Her sinking on the fast clock.
fn trawler() -> Arc<MatchConfig> {
    let args = MatchArgs::parse(&[
        "--ship=trawler".to_owned(),
        "--seed=1701".to_owned(),
        "--seats=8".to_owned(),
        "--fast".to_owned(),
        format!("--data={}", bots::data_root()),
    ]);
    let mut problems = Vec::new();
    RunMatch::chosen_config(&args, &mut problems)
        .unwrap_or_else(|| panic!("no match: {}", problems.join("; ")))
}

fn bots_match(config: &Arc<MatchConfig>) -> MatchLoop {
    let runner = bots::bots_only(config, None);
    MatchLoop::of(runner, 0, Arc::new(Mutex::new(Wish::default())), None)
}

#[test]
fn a_bot_match_on_the_trawler_is_heard_and_every_sound_is_in_the_kit() {
    let config = trawler();
    let mut match_heard = Recorded::new(&config, 0, RATE).expect("the kit loads");
    let mut loudest = 0.0f32;
    let mut most_voices = 0;
    let mut ticks = 0;
    let mut captioned = std::collections::BTreeSet::new();
    let (mut clipped, mut samples) = (0usize, 0usize);
    while ticks < 120 * Ticks::RATE {
        let Some(tick) = match_heard.tick() else {
            break;
        };
        loudest = tick.iter().fold(loudest, |m, s| m.max(s.abs()));
        clipped += tick.iter().filter(|s| s.abs() >= 0.999).count();
        samples += tick.len();
        most_voices = most_voices.max(match_heard.voices());
        captioned.extend(match_heard.captions().iter().map(|c| c.words));
        ticks += 1;
    }
    assert!(captioned.contains("Footsteps"), "{captioned:?}");
    assert!(
        captioned.len() > 3,
        "a match's sounds are told: {captioned:?}"
    );

    let heard = &match_heard.heard();
    let told = format!("{heard:?}");
    let clipped = clipped as f64 / samples.max(1) as f64;
    eprintln!(
        "tick {ticks}: {told}; {most_voices} voices at most, peak {loudest}, {:.3}% clipped",
        clipped * 100.0
    );
    assert!(heard.missing.is_empty(), "no sound missing: {told}");
    assert!(heard.cues > 100, "a match is heard: {told}");
    assert!(
        heard.sounded * 10 >= heard.cues * 9,
        "nearly every cue sounds: {told}"
    );
    for kind in ["Footstep", "Grunt", "Creak", "Holed"] {
        assert!(heard.kinds.contains_key(kind), "{kind}: {told}");
    }
    assert!(most_voices > 4, "cues over the beds: {most_voices}");
    assert!(loudest > 0.01 && loudest.is_finite(), "heard: {loudest}");
    assert!(
        loudest <= shoal_audio::LIMIT_CEILING && clipped == 0.0,
        "the master limiter holds the mix under full scale: {loudest}"
    );
}

#[test]
fn the_settings_volumes_reach_the_buses() {
    let settings = GameSettings {
        master: 0.5,
        music: 0.25,
        effects: 0.75,
        ..GameSettings::default()
    };
    let volumes = bus_volumes(&settings);
    assert_eq!(
        volumes,
        [
            (Bus::Master, 0.5),
            (Bus::Music, 0.25),
            (Bus::Sfx, 0.75),
            (Bus::Ambience, 0.75),
            (Bus::Ui, 0.75),
        ]
    );
    let loud = GameSettings {
        master: 7.0,
        music: -1.0,
        ..GameSettings::default()
    };
    assert_eq!(bus_volumes(&loud)[0], (Bus::Master, 1.0));
    assert_eq!(bus_volumes(&loud)[1], (Bus::Music, 0.0));
}

#[test]
fn the_master_volume_at_nothing_silences_the_match() {
    let config = trawler();
    let (mut audio, mut mixer) = Audio::offline(RATE);
    assert!(audio.wait_loaded());
    audio.begin_match(&config, 0);
    let mut game = bots_match(&config);
    game.hearing = audio.hearing();
    let per_tick = (RATE as f64 * Ticks::SECONDS_PER_TICK) as usize;
    let mut buffer = vec![0.0f32; per_tick * 2];
    let mut frame = |audio: &mut Audio, game: &mut MatchLoop, mixer: &mut Mixer| {
        game.step();
        let (then, now) = (&game.then, &game.now);
        let camera = view::eye(
            then,
            now,
            0,
            now.seats[0].facing,
            0.0,
            view::EYE_HEIGHT,
            1.0,
        );
        let piece = |p: i32| {
            let (at, turn) = view::place(then, now, p, 1.0);
            view::matrix(at, turn)
        };
        let dt = Ticks::SECONDS_PER_TICK as f32;
        audio.on_frame(dt, camera.position, camera.forward(), Some(&piece));
        mixer.render(&mut buffer);
        buffer.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    };
    let mut heard = 0.0f32;
    for _ in 0..30 {
        heard = heard.max(frame(&mut audio, &mut game, &mut mixer));
    }
    assert!(heard > 0.001, "heard at the settings' volumes: {heard}");
    audio.set_volumes(&GameSettings {
        master: 0.0,
        ..GameSettings::default()
    });
    frame(&mut audio, &mut game, &mut mixer);
    frame(&mut audio, &mut game, &mut mixer);
    for _ in 0..10 {
        assert_eq!(frame(&mut audio, &mut game, &mut mixer), 0.0);
    }

    let settings = GameSettings::default();
    audio.set_volumes(&settings);
    let mut loudest = |audio: &mut Audio, frames: usize| {
        let heard = (0..frames).map(|_| frame(audio, &mut game, &mut mixer));
        heard.fold(0.0f32, f32::max)
    };
    assert!(
        loudest(&mut audio, 10) > 0.001,
        "back at the settings' volumes"
    );
    audio.window_in_front(false, &settings);
    loudest(&mut audio, 2);
    assert_eq!(loudest(&mut audio, 10), 0.0, "silent behind another window");
    audio.window_in_front(true, &settings);
    assert!(loudest(&mut audio, 10) > 0.001, "and back in front");
    let playing_on = GameSettings {
        mute_in_background: false,
        ..GameSettings::default()
    };
    audio.window_in_front(false, &playing_on);
    loudest(&mut audio, 2);
    assert!(loudest(&mut audio, 10) > 0.001, "heard behind, where asked");
}

#[test]
fn cues_wait_for_the_window_and_a_backlog_is_dropped() {
    let config = trawler();
    let (mut audio, _mixer) = Audio::offline(RATE);
    audio.begin_match(&config, 0);
    let mut game = bots_match(&config);
    game.hearing = audio.hearing();
    for _ in 0..30 * 20 {
        game.step();
    }
    let shared = Arc::clone(&audio.game.as_ref().unwrap().shared);
    let pending = shared.published().cues.len();
    assert!(pending > 0 && pending <= MAX_PENDING, "{pending}");
    assert_eq!(
        shared.published().latest.as_ref().map(|l| l.tick),
        Some(game.now.tick)
    );
    audio.wait_loaded();
    audio.on_frame(
        0.016,
        Vec3::new(0.0, 5.0, 0.0),
        Vec3::X,
        Some(&|_| Mat4::IDENTITY),
    );
    assert!(shared.published().cues.is_empty(), "taken");
    assert_eq!(audio.heard().cues, pending);
}

#[test]
fn the_listening_seat_is_the_planners() {
    let config = trawler();
    let (mut whole, _mixer) = Audio::offline(RATE);
    whole.begin_match(&config, 2);
    let audio = whole.game.as_ref().unwrap();
    assert_eq!(audio.shared.listener_seat.load(Ordering::Relaxed), 2);
    audio.set_listener_seat(None);
    let mut hearing = audio.hearing();
    let game = bots_match(&config);
    hearing.on_tick(&game.then, &game.now, &[]);
    assert_eq!(hearing.planner.as_ref().unwrap().listener_seat, -1);
    audio.set_listener_seat(Some(5));
    hearing.on_tick(&game.then, &game.now, &[]);
    assert_eq!(hearing.planner.as_ref().unwrap().listener_seat, 5);
}

/// The loudest heard.
fn menu_frames(audio: &mut Audio, mixer: &mut Mixer, frames: usize) -> f32 {
    let mut buffer = vec![0.0f32; (RATE / 60) as usize * 2];
    let mut loudest = 0.0f32;
    for _ in 0..frames {
        audio.on_frame(1.0 / 60.0, Vec3::new(0.0, 12.0, 0.0), Vec3::NEG_Z, None);
        mixer.render(&mut buffer);
        loudest = buffer.iter().fold(loudest, |m, s| m.max(s.abs()));
    }
    loudest
}

/// Kept from its own tick or, after a jump, made: the schedule's pose a second before.
#[test]
fn her_pose_a_second_before_is_the_schedules_and_made_once() {
    let schedule = trawler().schedule();
    let told = |pose: &ShipPose| (pose.sink, pose.trim_deg, pose.heel_deg, pose.levels.clone());
    let mut past = Past::default();
    let mut kept = BTreeMap::new();
    for tick in (0..80).chain(3000..3080).chain(40..60) {
        let now = schedule.pose_at(tick);
        kept.insert(tick, Arc::clone(&now));
        let before = past.second_before(tick, &now, &schedule);
        let wanted = (tick - Ticks::RATE).max(0);
        assert_eq!(told(&before), told(&schedule.posed(wanted)), "at {tick}");
        if tick >= 30 && !kept.contains_key(&3000) {
            assert!(Arc::ptr_eq(&before, &kept[&wanted]), "made anew at {tick}");
        }
    }
    assert!(past.0.len() <= Ticks::RATE as usize + 1);
}

/// The menu's tune carries on after a match, never started over.
#[test]
fn the_menu_is_heard_and_gives_way_to_the_match() {
    let (mut audio, mut mixer) = Audio::offline(RATE);
    assert!(audio.wait_loaded());
    assert!(
        menu_frames(&mut audio, &mut mixer, 120) > 0.001,
        "the menu heard"
    );
    assert_eq!(audio.music.current(), Some(Tune::Menu));
    assert!(audio.menu.is_some(), "its sea and wind");
    let voices = mixer.active_voices();
    assert!(voices >= 3, "a tune and two beds: {voices}");

    let config = trawler();
    audio.begin_match(&config, 0);
    assert!(audio.menu.is_none(), "the menu's beds go with a match");
    let frame = |audio: &mut Audio| {
        audio.on_frame(0.016, Vec3::Y, Vec3::NEG_Z, Some(&|_| Mat4::IDENTITY));
    };
    frame(&mut audio);
    let loading = audio.music.current();
    assert_eq!(loading, Some(Tune::Menu), "until the match steps");
    let mut game = bots_match(&config);
    game.hearing = audio.hearing();
    game.step();
    frame(&mut audio);
    assert_eq!(audio.music.current(), Some(Tune::Match));

    // The match won, its layers are gone; the next one has them again.
    let won = SoundCue::new(sound::CueKind::WinSting, 1, -1);
    audio.game.as_ref().unwrap().shared.published().cues = vec![won];
    frame(&mut audio);
    mixer.render(&mut vec![0.0; RATE as usize]);
    frame(&mut audio);
    assert!(audio.music.score.levels().is_empty());
    audio.begin_match(&config, 0);
    game.hearing = audio.hearing();
    game.step();
    frame(&mut audio);
    assert!(!audio.music.score.levels().is_empty());
    assert_eq!(audio.music.score.sounding(), None);

    audio.end_match();
    menu_frames(&mut audio, &mut mixer, 2);
    assert_eq!(audio.music.current(), Some(Tune::Menu));
    assert!(audio.menu.is_some(), "back with the menu");
}

#[test]
fn a_match_watched_follows_the_seat_listened_to() {
    let config = trawler();
    let watched = MatchAudio::new(&config, -1);
    assert!(watched.watched && watched.local_seat == 0);
    assert!(!MatchAudio::new(&config, 2).watched);
}

#[test]
fn the_match_won_is_heard_with_the_music_off() {
    let config = trawler();
    let ends = |music: f32| {
        let (mut audio, mut mixer) = Audio::offline(RATE);
        assert!(audio.wait_loaded());
        audio.set_volumes(&GameSettings {
            music,
            ..GameSettings::default()
        });
        audio.begin_match(&config, 0);
        let mut game = bots_match(&config);
        game.hearing = audio.hearing();
        game.step();
        let won = SoundCue::new(sound::CueKind::WinSting, 1, -1);
        let shared = Arc::clone(&audio.game.as_ref().unwrap().shared);
        shared.published().cues = vec![won];
        audio.on_frame(0.016, Vec3::Y, Vec3::NEG_Z, Some(&|_| Mat4::IDENTITY));
        mixer.render(&mut vec![0.0; 256]);
        assert_eq!(audio.heard().sounded, 1);
        audio.music.score.sounding()
    };
    assert_eq!(ends(0.8), Some(Moment::Won));
    assert_eq!(ends(0.0), None, "an effect of its own");
}

/// Its track and its act, and neither the menu's tune nor its sea; skipped, both are back.
#[test]
fn a_film_alone_is_heard_and_the_menu_after_it() {
    let (mut audio, mut mixer) = Audio::offline(RATE);
    audio.begin_film();
    assert!(audio.wait_loaded());
    menu_frames(&mut audio, &mut mixer, 2);
    assert_eq!((audio.music.current(), mixer.active_voices()), (None, 0));
    let (track, act) = {
        let kit = &audio.loaded.as_ref().unwrap().kit;
        let track = kit.film.keys().next().unwrap().clone();
        (track, kit.music.film.keys().next().unwrap().clone())
    };
    audio.film_score(Some(&act));
    audio.film(&track);
    menu_frames(&mut audio, &mut mixer, 2);
    assert_eq!((audio.music.current(), mixer.active_voices()), (None, 2));
    audio.end_film();
    menu_frames(&mut audio, &mut mixer, 180);
    assert_eq!(audio.music.current(), Some(Tune::Menu));
    assert!(audio.menu.is_some());
    audio.film(&track);
    let before = mixer.active_voices();
    menu_frames(&mut audio, &mut mixer, 1);
    assert_eq!(mixer.active_voices(), before, "no film, no track of it");
}

/// Headphones waking take nothing for seconds, and the act on the film's card loops.
#[test]
fn a_film_skipped_while_the_device_stalls_is_not_heard_in_the_match() {
    let (mut audio, mut mixer) = Audio::offline(RATE);
    assert!(audio.wait_loaded());
    audio.begin_film();
    audio.film_score(Some("film_card"));
    menu_frames(&mut audio, &mut mixer, 2);
    assert_eq!(mixer.active_voices(), 1, "the act");

    let unheard = |audio: &mut Audio| {
        for _ in 0..1100 {
            audio.on_frame(0.005, Vec3::Y, Vec3::NEG_Z, None);
        }
    };
    unheard(&mut audio);
    audio.end_film();
    unheard(&mut audio);
    let config = trawler();
    audio.begin_match(&config, 0);
    let mut game = bots_match(&config);
    game.hearing = audio.hearing();
    game.step();
    audio.on_frame(0.005, Vec3::Y, Vec3::NEG_Z, Some(&|_| Mat4::IDENTITY));
    assert_eq!(audio.music.current(), Some(Tune::Match));

    audio.end_match();
    audio.music.leave_match(audio.out.ctl());
    let mut buffer = vec![0.0f32; RATE as usize / 5];
    for _ in 0..30 {
        audio.out.update();
        mixer.render(&mut buffer);
    }
    assert_eq!(mixer.active_voices(), 0, "nothing of the film or the menu");
}

#[test]
fn a_control_pressed_or_pointed_at_is_heard() {
    let (mut audio, mut mixer) = Audio::offline(RATE);
    assert!(audio.wait_loaded());
    audio.set_volumes(&GameSettings {
        music: 0.0,
        ..GameSettings::default()
    });
    let before = mixer.active_voices();
    audio.ui(UiEvent::Pressed);
    audio.ui(UiEvent::Selected);
    let mut buffer = vec![0.0f32; 256];
    mixer.render(&mut buffer);
    assert_eq!(mixer.active_voices(), before + 2);
}
