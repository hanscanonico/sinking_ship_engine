//! The sinking's particles (C4): Unity's GashTests' particle half (TheCuesThrowGrains,
//! GrainsEmittedTogetherAreThoseAsked, AJetTakesOnlyWhatItsSystemHasRoomFor,
//! TheSeaJettingInStreaks, SteamInsideHerPuffsSmall), AroundEyeTests' particle tests and
//! SmokeSteamTests, asserted on the systems' grains rather than Unity's renderers; and the same
//! cues making the same sprites.

mod sinking_common;

use drawing::fx_cue::{FxCue, Kind, What};
use drawing::gash_fx::{self as fx, GashFx, Holder, System};
use drawing::gash_planner::{self as gash, GashPlanner};
use drawing::particles::{Drawn, Grain, Space};
use drawing::sprites::{Sprite, SpriteLook};
use glam::{Affine3A, Quat, Vec3};
use sim::vec3::Vec3 as SimVec3;
use sinking_common::sim;
use std::sync::Arc;

fn here() -> Affine3A {
    Affine3A::IDENTITY
}

/// The default match's strike cues (Unity's `Schedule` and `planner.Strike`).
fn strike_cues() -> Vec<FxCue> {
    let (config, schedule) = sim("", "1701");
    let mut planner = GashPlanner::new(
        Arc::clone(&schedule),
        config.ship.structure.clone(),
        None,
        10.0,
    );
    let mut cues = Vec::new();
    planner.strike(schedule.hit_tick(), &mut cues);
    cues
}

#[test]
fn the_cues_throw_grains() {
    let cues = strike_cues();
    let mut fx = GashFx::new(7, None);
    for cue in &cues {
        fx.play(cue, &here(), None);
    }

    assert!(fx.grains() > fx::SHEET_GRAINS, "the sheets and the mist");
    let lying = cues
        .iter()
        .filter(|cue| cue.what == Kind::Froth || cue.what == Kind::Bubbles)
        .count();
    assert!(lying > 0);
    assert_eq!(
        fx.lying(),
        lying,
        "a patch of foam for each stretch and boil"
    );
    let mut patches = Vec::new();
    fx.foam(&mut patches);
    assert_eq!(patches.len(), lying);
    for patch in &patches {
        assert!(patch.surface > 0.0 && patch.surface <= 1.0);
        assert!((patch.deep - (patch.surface * 0.8)).abs() < 1e-6);
        assert!(
            patch.along.y.abs() < 1e-6 && patch.across.y.abs() < 1e-6,
            "level"
        );
        assert!(patch.along.dot(patch.across).abs() < 1e-5);
    }

    fx.advance(1.0);
    assert_eq!(fx.lying(), lying, "lying a while");
    assert!(
        fx.system(System::Churn).count() > 0,
        "churning white over it"
    );
    fx.advance(gash::GASH_SECONDS as f32);
    assert_eq!(fx.lying(), 0, "and gone");
    fx.clear();
    assert_eq!(fx.grains(), 0);
}

/// A burst's grains are emitted together, each with what it was asked: as many as asked, each
/// just born, turned, sized, and thrown from along the stretch of the gash it bursts from.
#[test]
fn grains_emitted_together_are_those_asked() {
    let mut fx = GashFx::new(7, None);
    let mut strike = FxCue::new(What::Strike { rise: 2.0 }, 0, SimVec3::new(0.0, 1.0, 0.0));
    strike.end = SimVec3::new(4.0, 1.0, 0.0);
    strike.toward = SimVec3::new(0.0, 0.0, 1.0);
    strike.strength = 1.0;
    fx.play(&strike, &here(), None);
    let grains = fx.system(System::Water).particles();
    assert_eq!(grains.len(), fx::SHEET_GRAINS, "every grain asked");
    assert_eq!(fx.asked(), fx::SHEET_GRAINS);
    for grain in grains {
        assert_eq!(grain.remaining_lifetime, grain.start_lifetime, "just born");
        assert!(grain.start_lifetime > 0.0);
        assert!(grain.start_size > 0.0, "sized");
        assert!((0.0..=360.0).contains(&grain.rotation), "turned");
        assert!(grain.velocity.length() > 0.0, "thrown");
        let depth = fx::SHEET_DEPTH;
        assert!(
            (-depth..=depth).contains(&grain.position.z),
            "on the gash, across it"
        );
        assert!(
            (-depth..=4.0 + depth).contains(&grain.position.x),
            "along it"
        );
    }
}

/// A jet works out only the grains its system has room for, and what the effects draw after it
/// is the same however many it took.
#[test]
fn a_jet_takes_only_what_its_system_has_room_for() {
    let thrown = What::Jet {
        rise: 3.0,
        drop: 1.0,
        source: -1,
    };
    let mut jet = FxCue::new(thrown, 0, SimVec3::new(0.0, 1.0, 0.0));
    jet.end = SimVec3::new(6.0, 1.0, 0.0);
    jet.toward = SimVec3::new(0.0, 0.0, -1.0);
    jet.strength = 1.0;
    jet.radius = 0.3;
    jet.inside = true;
    let mut burst = FxCue::new(What::Spray { rise: 2.0 }, 0, SimVec3::new(0.0, 1.0, 0.0));
    burst.end = SimVec3::new(2.0, 1.0, 0.0);
    burst.toward = SimVec3::new(0.0, 0.0, 1.0);
    burst.strength = 1.0;
    let thrown = |full: bool| -> Vec<Vec3> {
        let mut fx = GashFx::new(7, None);
        if full {
            let stream = fx.system_mut(System::StreamInside);
            let most = stream.settings().max_particles;
            let plain = Grain::plain(stream.settings());
            stream.emit(&vec![plain; most]);
        }

        let most = fx.system(System::StreamInside).settings().max_particles;
        let before = fx.system(System::StreamInside).count();
        fx.play(&jet, &here(), None);
        let after = fx.system(System::StreamInside).count();
        assert!(after <= most, "no more than it holds");
        assert_eq!(
            after > before,
            !full,
            "a jet into an empty one, none into a full one"
        );
        assert_eq!(
            fx.asked(),
            after - before,
            "no grain worked out but what its system took"
        );
        assert!(
            fx.system(System::ChurnInside).count() > 0,
            "a veil of spray where it lands, inside her"
        );
        fx.play(&burst, &here(), None);
        fx.system(System::Water)
            .particles()
            .iter()
            .map(|grain| grain.position)
            .collect()
    };

    let after_empty = thrown(false);
    let after_full = thrown(true);
    assert!(!after_empty.is_empty(), "the burst thrown");
    assert_eq!(
        after_full, after_empty,
        "the same grains after it, however many the jet took"
    );
}

/// The sea jetting in through her gash streaks along its flight, inside her and out.
#[test]
fn the_sea_jetting_in_streaks() {
    let fx = GashFx::new(7, None);
    for which in [System::Stream, System::StreamInside] {
        match fx.system(which).settings().drawn {
            Drawn::Stretch { velocity_scale, .. } => {
                assert!(velocity_scale > 0.0, "{} along its flight", which.name())
            }
            other => panic!("{} streaks, not {other:?}", which.name()),
        }
    }

    let mut fx = fx;
    let thrown = What::Jet {
        rise: 3.0,
        drop: 1.0,
        source: -1,
    };
    let mut jet = FxCue::new(thrown, 0, SimVec3::new(0.0, 1.0, 0.0));
    jet.end = SimVec3::new(2.0, 1.0, 0.0);
    jet.toward = SimVec3::new(0.0, 0.0, -1.0);
    jet.radius = 0.3;
    fx.play(&jet, &here(), None);
    let mut sprites = Vec::new();
    fx.sprites(&mut sprites);
    let streaks: Vec<&Sprite> = sprites
        .iter()
        .filter(|sprite| sprite.look == SpriteLook::Stream)
        .collect();
    assert!(!streaks.is_empty());
    for streak in streaks {
        let along = streak.stretch.expect("drawn stretched");
        assert!(along.length() > streak.size, "longer than it is wide");
        assert!(!streak.inside);
    }
}

/// Steam off a drowned boiler front inside her puffs small, under a stokehold's height.
#[test]
fn steam_inside_her_puffs_small() {
    let mut fx = GashFx::new(7, None);
    let mut steam = FxCue::new(What::Steam { seconds: 2.0 }, 0, SimVec3::new(0.0, 1.0, 0.0));
    steam.inside = true;
    steam.strength = 1.0;
    fx.play(&steam, &here(), None);
    fx.advance(1.0);
    let puffs = fx.system(System::Steam).particles();
    assert!(puffs.len() > 5, "steaming");
    for puff in puffs {
        assert!(puff.start_size < 2.0, "a puff under a stokehold's height");
    }
}

/// A splash's thrown water is drawn as drops, never as balls hung in the air (#232).
#[test]
fn a_splash_throws_drops_not_balls() {
    let mut fx = GashFx::new(7, None);
    let thrown = What::Splash {
        seat: -1,
        rise: 2.0,
    };
    let splash = FxCue::new(thrown, 1, SimVec3::new(0.0, 0.0, 0.0));
    fx.play(&splash, &here(), Some(Vec3::new(0.0, 40.0, 0.0)));
    let grains = fx.system(System::Water).particles();
    assert!(!grains.is_empty());
    for grain in grains {
        assert!(grain.start_size <= (fx::MOST_DROP * fx::DROP_DRAWN) + 1e-4);
    }
}

/// A collapse behind the eye blows its grit on past it, the way from the collapse, and none of
/// it is drawn bigger than a speck near the eye.
#[test]
fn grit_blows_past_the_eye_from_behind() {
    let mut fx = GashFx::new(7, None);
    let eye = Vec3::new(0.0, 1.6, 0.0);
    fx.drift(Vec3::new(-8.0, 1.0, 0.0), eye);
    fx.advance(1.0);
    let grains = fx.system(System::Drift).particles();
    assert!(grains.len() > 5, "blowing");
    for grain in grains {
        assert!(
            grain.velocity.x > 0.0,
            "on past the eye, away from the collapse"
        );
        assert!(grain.start_size <= fx::GRIT_SPECK + 1e-6, "a speck");
        if grain.position.distance(eye) < fx::GRIT_CLEAR * 0.5 {
            assert_eq!(grain.start_size, 0.0, "nothing in the eye's face");
        }
    }

    fx.advance(fx::DRIFT_SECONDS);
    fx.advance(fx::DRIFT_LIFE + 0.1);
    assert_eq!(fx.system(System::Drift).count(), 0, "and it falls quiet");
}

/// A speck is drawn smaller as it nears the eye, nothing within half of GRIT_CLEAR, all of
/// itself past it.
#[test]
fn a_speck_shrinks_near_the_eye() {
    assert_eq!(fx::speck_share(1.0, 999), 0.0);
    let middling = fx::speck_share(fx::GRIT_CLEAR * 0.75, 999);
    assert!((0.1..=0.9).contains(&middling));
    assert!((fx::speck_share(fx::GRIT_CLEAR + 1.0, 999) - 1.0).abs() < 0.001);
    assert!((fx::speck_share(fx::GRIT_CLEAR + 1.0, 0) - 0.6).abs() < 0.001);
}

/// Runnels run on the planks of a heeled deck and stream down it, for as long as told and no
/// longer.
#[test]
fn runnels_stream_down_the_planks() {
    let mut fx = GashFx::new(7, None);
    let heel = Quat::from_axis_angle(Vec3::X, 12f32.to_radians());
    let up = heel * Vec3::Y;
    let downhill = heel * Vec3::Z;
    let start = Vec3::new(1.0, 2.0, 3.0);
    fx.runnels(start, downhill, up, 3.0, 1.0, None);
    assert!(fx.streams());
    fx.advance(0.8);
    let grains = fx.system(System::Runnels).particles();
    assert!(grains.len() > 5, "streaming");
    for grain in grains {
        assert!(
            (grain.position - start).dot(up).abs() < 0.01,
            "on the planks"
        );
        assert!(grain.velocity.dot(up).abs() < 0.01, "along them");
        assert!(grain.velocity.dot(downhill) > 0.0, "down them");
        assert!(
            (grain.position - start).dot(downhill) < 3.05,
            "no further than the run"
        );
    }

    let mut sprites = Vec::new();
    fx.sprites(&mut sprites);
    for sprite in sprites.iter().filter(|s| s.look == SpriteLook::Runnel) {
        let lying = sprite.lying.expect("lying on the planks");
        assert!((lying - up).length() < 1e-5);
    }

    fx.advance(1.0);
    fx.advance(fx::RUNNEL_LIFE + 0.1);
    assert!(!fx.streams());
    assert_eq!(fx.system(System::Runnels).count(), 0, "and it runs dry");
    fx.runnels(start, downhill, up, 3.0, 1.0, None);
    fx.advance(0.5);
    fx.clear();
    assert_eq!(fx.grains(), 0, "cleared as a replay is sought");
}

/// Runnels told the deck's node stream in its space: however she heaves as they run, they stay
/// on her planks.
#[test]
fn runnels_keep_to_their_deck_as_she_moves() {
    let mut fx = GashFx::new(7, None);
    let deck = Affine3A::from_rotation_translation(
        Quat::from_axis_angle(Vec3::X, 20f32.to_radians()),
        Vec3::new(0.0, 3.0, 0.0),
    );
    let holder = Holder {
        id: 1,
        to_world: deck,
    };
    fx.runnels(
        deck.transform_point3(Vec3::new(0.0, 0.02, 0.0)),
        deck.transform_vector3(Vec3::X),
        deck.transform_vector3(Vec3::Y),
        3.0,
        1.0,
        Some(holder),
    );
    fx.advance(0.5);
    assert_eq!(
        fx.system(System::Runnels).settings().space,
        Space::Held,
        "in her space"
    );
    let grains = fx.system(System::Runnels).particles();
    assert!(grains.len() > 5, "streaming");
    for grain in grains {
        assert!((grain.position.y - 0.02).abs() < 0.01, "on her planks");
        assert!(grain.velocity.x > 0.0, "down them");
    }

    let held = grains.len();

    // She heaves: the runnels drawn go with her deck.
    let heaved = Affine3A::from_rotation_translation(
        Quat::from_axis_angle(Vec3::X, 35f32.to_radians()),
        Vec3::new(0.0, 5.0, 1.0),
    );
    fx.hold_runnels(heaved);
    let planks = heaved.transform_vector3(Vec3::Y);
    let mut sprites = Vec::new();
    fx.sprites(&mut sprites);
    let runnels: Vec<&Sprite> = sprites
        .iter()
        .filter(|s| s.look == SpriteLook::Runnel)
        .collect();
    assert_eq!(runnels.len(), held);
    for sprite in runnels {
        let over = (sprite.at - Vec3::from(heaved.translation)).dot(planks);
        assert!((over - 0.02).abs() < 0.01, "on her planks as she heaves");
        assert!((sprite.lying.unwrap() - planks).length() < 1e-5);
    }
}

/// Smoke reads as thinning grey-brown coal smoke, not an opaque black ball, and steam as a quick
/// white burst (#276).
#[test]
fn soot_is_grey_brown_and_steam_a_quick_burst() {
    let grey = (0.299 * drawing::sprites::SOOT_COLOUR.x)
        + (0.587 * drawing::sprites::SOOT_COLOUR.y)
        + (0.114 * drawing::sprites::SOOT_COLOUR.z);
    assert!(grey > 0.2, "a belch of soot drawn as a black ball");
    const { assert!(drawing::sprites::SOOT_GLOW > 0.0) };
    const { assert!(fx::STEAM_LIFE <= 2.0, "steam that hangs as a puff") };
    const { assert!(fx::STEAM_GROWN >= 4.0, "steam that does not spread") };
}

/// A puff thins as it ages: steam, soot, mist and churn play the puffs' sheet.
#[test]
fn a_puff_thins_as_it_ages() {
    let fx = GashFx::new(7, None);
    for which in [System::Steam, System::Soot, System::Mist, System::Churn] {
        let sheet = fx.system(which).settings().sheet;
        assert!(sheet.is_some(), "{} stands whole to its end", which.name());
        assert_eq!(which.look().texture(), "textures/smoke/trail.png");
        assert_eq!(which.look().sheet(), Some((4, 4)));
    }

    for which in [System::Water, System::Dust, System::Rain] {
        assert!(
            fx.system(which).settings().sheet.is_none(),
            "{}",
            which.name()
        );
    }
}

/// Spray thrown inside her goes to the copies that do not glow, in the sea's grey-green.
#[test]
fn spray_inside_her_does_not_glow() {
    let mut fx = GashFx::new(7, None);
    let mut strike = FxCue::new(What::Strike { rise: 2.0 }, 0, SimVec3::new(0.0, 1.0, 0.0));
    strike.end = SimVec3::new(4.0, 1.0, 0.0);
    strike.inside = true;
    fx.play(&strike, &here(), None);
    assert_eq!(fx.system(System::Water).count(), 0);
    assert_eq!(fx.system(System::WaterInside).count(), fx::SHEET_GRAINS);
    let mut sprites = Vec::new();
    fx.sprites(&mut sprites);
    assert_eq!(sprites.len(), fx::SHEET_GRAINS);
    for sprite in &sprites {
        assert!(sprite.inside);
        assert_eq!(sprite.look.glow(sprite.inside), Vec3::ZERO);
        assert!(sprite.colour.w <= fx::INSIDE_OPACITY + 1e-6);
    }

    assert!(
        SpriteLook::Water.glow(false).x > 0.0,
        "out under the sky it glows"
    );
}

/// What a frame draws.
fn frames(seed: u64, cues: &[FxCue]) -> Vec<Vec<Sprite>> {
    let mut fx = GashFx::new(seed, Some(Box::new(|at: Vec3| 0.1 * at.x.sin())));
    let ship = Affine3A::from_rotation_translation(
        Quat::from_axis_angle(Vec3::Y, 0.3),
        Vec3::new(5.0, 0.0, -2.0),
    );
    let steam = FxCue::new(
        What::Steam { seconds: 1.5 },
        0,
        SimVec3::new(10.0, 8.0, 0.0),
    );
    let mut belch = FxCue::new(What::Belch, 0, SimVec3::new(12.0, 20.0, 0.0));
    belch.strength = 0.7;
    let mut shown = Vec::new();
    for cue in cues.iter().chain([&steam, &belch]) {
        fx.play(cue, &ship, Some(Vec3::new(0.0, 4.0, 0.0)));
    }

    fx.rain(Vec3::new(0.0, 4.0, 0.0), Vec3::X, 0.8, 1.0);
    fx.drift(Vec3::new(-6.0, 4.0, 0.0), Vec3::new(0.0, 4.0, 0.0));
    for _ in 0..12 {
        fx.advance(1.0 / 60.0);
        let mut sprites = Vec::new();
        fx.sprites(&mut sprites);
        shown.push(sprites);
    }

    fx.advance(0.75);
    let mut sprites = Vec::new();
    fx.sprites(&mut sprites);
    shown.push(sprites);
    shown
}

#[test]
fn the_same_cues_draw_the_same_sprites() {
    let cues = strike_cues();
    let first = frames(1701, &cues);
    let again = frames(1701, &cues);
    assert!(first.iter().all(|frame| !frame.is_empty()));
    assert_eq!(
        first, again,
        "the same cues, the same sprites, frame by frame"
    );
    let other = frames(1702, &cues);
    assert_ne!(first, other, "another seed throws them otherwise");
    for sprite in first.iter().flatten() {
        assert!(sprite.at.is_finite(), "{sprite:?}");
        assert!(sprite.size.is_finite() && sprite.size >= 0.0);
        assert!((0.0..=1.0).contains(&sprite.fade));
        assert!(sprite.colour.is_finite());
    }
}

/// A patch of a swimmer's wake so far from the eye.
fn wake_at(x: f32, distance: f32) -> drawing::people_fx::Wake {
    drawing::people_fx::Wake {
        at: Vec3::new(x, 0.0, 0.0),
        along: Vec3::X,
        size: glam::Vec2::new(0.9, 2.2),
        strength: 0.5,
        seconds: 3.0,
        distance,
    }
}

/// Swimmers' wakes share the splashes' cap: at most WAKES_LYING of SPLASHES_LYING, the nearest
/// kept, and a splash coming down with every place taken takes a wake's.
#[test]
fn wakes_lie_within_the_splashes_cap_nearest_first() {
    let mut fx = GashFx::new(5, None);
    for i in 0..20 {
        fx.wake(&wake_at(i as f32, 30.0 - i as f32));
        assert!(fx.wakes_lying() <= fx::WAKES_LYING);
        assert!(fx.splashes_lying() <= fx::SPLASHES_LYING);
    }
    assert_eq!(fx.wakes_lying(), fx::WAKES_LYING);
    let mut patches = Vec::new();
    fx.foam(&mut patches);
    let mut kept: Vec<f32> = patches.iter().map(|p| p.middle.x).collect();
    kept.sort_by(f32::total_cmp);
    assert_eq!(kept, vec![15.0, 16.0, 17.0, 18.0, 19.0], "the nearest kept");

    // A wake further than all lying is not laid.
    fx.wake(&wake_at(99.0, 50.0));
    patches.clear();
    fx.foam(&mut patches);
    assert!(patches.iter().all(|p| p.middle.x != 99.0));

    // Splashes fill the rest, then take the wakes' places.
    for i in 0..fx::SPLASHES_LYING {
        fx.splash(Vec3::new(-10.0 * i as f32, 0.0, 0.0), 0.5, 1.0);
        assert!(fx.splashes_lying() <= fx::SPLASHES_LYING);
    }
    assert_eq!(fx.splashes_lying(), fx::SPLASHES_LYING);
    assert_eq!(fx.wakes_lying(), 0, "every splash came down");

    // With every place a splash's, no wake lies.
    fx.wake(&wake_at(0.0, 1.0));
    assert_eq!(fx.wakes_lying(), 0);

    // A wake thins away and is gone in its seconds.
    let mut fx = GashFx::new(5, None);
    fx.wake(&wake_at(0.0, 5.0));
    patches.clear();
    fx.foam(&mut patches);
    let fresh = patches[0].surface;
    fx.advance(2.0);
    patches.clear();
    fx.foam(&mut patches);
    assert!(patches[0].surface < fresh);
    fx.advance(1.1);
    assert_eq!(fx.lying(), 0);
}
