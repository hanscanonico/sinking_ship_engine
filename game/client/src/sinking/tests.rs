//! Her sinking as the window would draw it, on the CPU: alone tick by tick, and in a bot match.

use super::scene::{Eye, Frame};
use super::*;
use crate::match_loop::MatchLoop;
use crate::seen::Seen;
use crate::wish::Wish;
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_state::MatchPhase;
use sim::sim_event::EventKind;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::ticks::Ticks;

pub(crate) fn config(ship: &str, seed: u64, fast: bool) -> Arc<MatchConfig> {
    let mut args = vec![
        format!("--ship={ship}"),
        format!("--seed={seed}"),
        "--seats=8".to_owned(),
        format!("--data={}", bots::data_root()),
    ];
    if fast {
        args.push("--fast".to_owned());
    }
    let args = MatchArgs::parse(&args);
    let rules = Arc::new(
        sim::match_rules::MatchRules::load(&args.data, sim::match_rules::MatchRules::DEFAULT_PATH)
            .expect("match rules"),
    );
    let mut scenario = Arc::new(reference_scenario(&format!("{ship}_open_sea")));
    if fast {
        scenario = MatchConfig::quickened(Some(&scenario), rules.fast_clock).expect("quickened");
    }
    let mut choices = sim::match_setup::MatchSetup::chosen(&RunMatch::choices(&args));
    choices
        .config(&rules, Some(&scenario))
        .expect("a match of these choices")
}

/// The scenarios these tests' seeds were timed on, frozen (ADR 0117, 0146).
fn reference_scenario(name: &str) -> sim::sink_scenario::SinkScenario {
    use sim::data::{DataFiles, SinkingLoaders};
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sim/tests/fixtures/reference"
    );
    let file = format!("sinking/{name}.json");
    let files = DataFiles::new(root);
    let value = files.file(&file).expect(&file);
    SinkingLoaders::read_sink_scenario(&value, &file, Some(&files))
        .unwrap_or_else(|error| panic!("{error}"))
}

pub(crate) fn first_tick(schedule: &SinkSchedule, kind: EventKind) -> i32 {
    (schedule.hit_tick().max(0)..=schedule.end_tick())
        .find(|&tick| schedule.events_at(tick).iter().any(|e| e.kind == kind))
        .unwrap_or(-1)
}

/// Her pose, no seat aboard.
pub(crate) fn seen(schedule: &SinkSchedule, tick: i32) -> Seen {
    let mut snapshot = Snapshot::new();
    snapshot.insert("tick".into(), SnapValue::Int(tick));
    snapshot.insert("seats".into(), SnapValue::Records(Arc::new(Vec::new())));
    snapshot.insert("phase".into(), SnapValue::Int(MatchPhase::Live as i32));
    Seen {
        tick,
        pose: schedule.pose_at(tick),
        seats: Vec::new(),
        snapshot: Arc::new(snapshot),
        hud: None,
        feed: Arc::default(),
        prompt: Arc::from(""),
        rules: Arc::default(),
        bonuses: None,
        config: None,
        ending: Default::default(),
        end_tick: schedule.end_tick(),
        eyes: -1,
        eye_hold: 1.0,
        eye_room: crate::view::EYE_HEIGHT,
        eye_wanted: crate::view::EYE_HEIGHT,
        events: Arc::from([]),
    }
}

/// Stepped on the match thread's half, shown on the window's.
struct Alone {
    schedule: Arc<SinkSchedule>,
    tick: SinkingTick,
    show: SinkingShow,
    then: Seen,
    now: Seen,
}

impl Alone {
    fn new(config: &Arc<MatchConfig>, from: i32) -> Alone {
        let schedule = config.schedule();
        let show = SinkingShow::new(config, None);
        let now = seen(&schedule, from);
        Alone {
            tick: show.ticker(),
            schedule,
            show,
            then: now.clone(),
            now,
        }
    }

    fn step(&mut self, eye: Eye) -> &Frame {
        let tick = self.now.tick + 1;
        let next = seen(&self.schedule, tick);
        self.then = std::mem::replace(&mut self.now, next);
        let events = self.schedule.events_at(tick);
        self.tick.on_tick(&self.then, &self.now, &events);
        self.show.show(&self.then, &self.now, 1.0, eye);
        &self.show.scene.frame
    }

    fn plan(&self) -> Arc<SinkingPlan> {
        Arc::clone(self.show.scene.plan().expect("her plan"))
    }
}

fn off_her() -> Eye {
    Eye {
        at: Vec3::new(-40.0, 15.0, 40.0),
        looking: Vec3::new(1.0, -0.3, -1.0).normalize(),
        seat: None,
    }
}

fn through(alone: &mut Alone, to: i32, eye: Eye, mut look: impl FnMut(i32, &Frame)) {
    while alone.now.tick < to {
        let tick = alone.now.tick + 1;
        let frame = alone.step(eye);
        look(tick, frame);
    }
}

fn at_point(alone: &Alone, point: sim::Vec3) -> Eye {
    let ship = scene::piece_matrix(&alone.then, &alone.now, 0, 1.0);
    Eye {
        at: ship.transform_point3(Vec3::new(point.x as f32, point.y as f32, point.z as f32)),
        looking: Vec3::X,
        seat: None,
    }
}

/// Falling half a metre a tick, told in the sea at the tick that takes its feet there.
#[test]
fn a_splash_waits_for_the_feet_drawn_to_be_in_the_sea() {
    use drawing::fx_cue::{FxCue, What};
    let config = config("trawler", 1701, true);
    let schedule = config.schedule();
    let (then, now) = (seen(&schedule, 10), seen(&schedule, 11));
    let to_ship = scene::piece_matrix(&then, &now, 0, 0.0).inverse();
    let falls = |mut seen: Seen, over: f32| {
        let at = to_ship.transform_point3(Vec3::new(30.0, over, 30.0));
        seen.seats = vec![crate::seen::SeatSeen {
            piece: 0,
            up: 0,
            feet: sim::Vec3::new(at.x.into(), at.y.into(), at.z.into()),
            facing: 0.0,
            body: sim::player_state::PlayerBody::Airborne,
            sloped: false,
            vel: sim::Vec3::ZERO,
            carried: false,
        }];
        seen
    };
    let (then, now) = (falls(then, 0.3), falls(now, -0.2));
    let what = What::Splash { seat: 0, rise: 1.0 };
    let mut cue = FxCue::new(what, now.tick, now.seats[0].feet);
    (cue.on_sea, cue.strength) = (true, 1.0);
    let step = Step {
        tick: now.tick,
        cues: vec![Played { cue, piece: 0 }],
        collapsed: Vec::new(),
        burning: Arc::default(),
    };
    let mut show = SinkingShow::new(&config, None);
    let scene = &mut show.scene;
    let stirs = |scene: &scene::SinkingScene| {
        let mut out = Vec::new();
        scene.stirs(&mut out);
        out.len()
    };
    scene.show(&[step], &then, &now, 0.0, off_her());
    assert_eq!(stirs(scene), 0, "its feet are 0.3 m over the sea");
    scene.show(&[], &then, &now, 0.5, off_her());
    assert_eq!(stirs(scene), 0, "and still over it");
    scene.show(&[], &then, &now, 0.7, off_her());
    assert_eq!(stirs(scene), 1, "in it");
    scene.show(&[], &then, &now, 0.8, off_her());
    assert_eq!(stirs(scene), 1, "once");
}

#[test]
fn rents_and_particles_come_with_the_strike() {
    let config = config("trawler", 1701, true);
    let schedule = config.schedule();
    let hit = schedule.hit_tick();
    let mut alone = Alone::new(&config, hit - 2);
    let (mut sprites, mut foam) = (0, 0);
    through(&mut alone, hit - 1, off_her(), |_, frame| {
        assert!(
            frame.rents.is_empty() && frame.sprites.is_empty(),
            "nothing before the strike"
        );
    });
    through(&mut alone, hit + 3 * Ticks::RATE, off_her(), |_, frame| {
        sprites = sprites.max(frame.sprites.len());
        foam = foam.max(frame.foam.len());
    });
    let torn = alone.show.scene.rents.count();
    assert!(torn > 0, "rents torn in her");
    assert_eq!(alone.show.scene.frame.rents.len(), torn, "each drawn");
    assert!(
        !alone.show.scene.take_laid().is_empty(),
        "their meshes to upload"
    );
    assert!(sprites > 50, "the strike's white water: {sprites}");
    assert!(foam > 0, "froth on the sea");
    let frame = &alone.show.scene.frame;
    for sprite in &frame.sprites {
        assert!(sprite.at.is_finite() && sprite.size.is_finite());
    }
    assert!(frame.iceberg.is_none(), "no iceberg without its models");
}

#[test]
fn her_body_is_drawn_piece_by_piece_once_she_parts() {
    let config = config("freighter", 1656700529, true);
    let schedule = config.schedule();
    let parted = first_tick(&schedule, EventKind::HullParted);
    assert!(parted > 0, "her seed parts her");
    let mut alone = Alone::new(&config, parted - Ticks::RATE);
    through(&mut alone, parted - 1, off_her(), |_, frame| {
        assert_eq!(frame.pieces.len(), 1, "whole");
        assert_eq!(frame.pieces[0].0, 0, "her whole ship");
    });
    let mut split = 0;
    through(
        &mut alone,
        parted + 4 * Ticks::RATE,
        off_her(),
        |tick, frame| {
            let standing = &schedule.pose_at(tick).standing;
            let drawn: Vec<i32> = frame.pieces.iter().map(|(piece, _)| *piece).collect();
            if standing.len() > 1 {
                split += 1;
                assert_eq!(
                    &drawn, standing,
                    "every piece standing, each once, aft to fore"
                );
                assert!(!drawn.contains(&0), "her whole ship no more");
            }
        },
    );
    assert!(split > 0, "she parts");
    let last = &alone.show.scene.frame.pieces;
    assert!(
        last.windows(2).all(|two| two[0].1 != two[1].1),
        "each piece where its own pose has it"
    );

    // Every piece's body worked out from its own layout, the cut ones within their stretch.
    let plan = alone.plan();
    assert_eq!(plan.pieces(), schedule.piece_count() as usize);
    assert!(plan.redraws_body());
    let bodies = Bodies::of(&plan, true, &drawing::bodywork::threads, None);
    let built: Vec<i32> = bodies.pieces.iter().map(|body| body.piece).collect();
    assert_eq!(
        built,
        (0..plan.pieces() as i32).collect::<Vec<_>>(),
        "a body to each piece"
    );
    for body in &bodies.pieces {
        assert!(!body.built.is_empty(), "piece {} drawn", body.piece);
        if body.piece == 0 {
            continue;
        }
        let span = plan.spans[body.piece as usize];
        let (vertices, _) = body.built.to_mesh();
        let (low, high) = vertices
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), v| {
                (low.min(v.pos[0]), high.max(v.pos[0]))
            });
        // Cut where she parts, her own ends kept as they are.
        let parts = &plan.spans[1..];
        let aft = parts.iter().fold(f64::MAX, |aft, span| aft.min(span.x));
        let fore = parts.iter().fold(f64::MIN, |fore, span| fore.max(span.y));
        let cut_aft = span.x > aft + 0.01;
        let cut_fore = span.y < fore - 0.01;
        assert!(cut_aft || cut_fore, "piece {} is cut", body.piece);
        // Her torn plate hangs out past the cut.
        assert!(
            (!cut_aft || low >= span.x as f32 - 3.0) && (!cut_fore || high <= span.y as f32 + 3.0),
            "piece {} from {low} to {high} within {span:?}",
            body.piece
        );
        for cut in &plan.cuts[body.piece as usize] {
            let ends = [cut.at + 0.05 * cut.toward, cut.at + 9.0 * cut.toward];
            let far = Vec3::new(0.0, 1e3, 1e3);
            let low = Vec3::X * ends[0].min(ends[1]) - far;
            let high = Vec3::X * ends[0].max(ends[1]) + far;
            let torn = body.built.near(low, high).len();
            assert!(torn > 1000, "piece {}: {torn} torn faces", body.piece);
        }
    }
}

#[test]
#[ignore = "times the Titanic's torn ends, optimised: --ignored --nocapture"]
fn the_titanics_torn_ends_are_timed() {
    let config = config("titanic", 1701, true);
    let mut plan = SinkingPlan::of(&config, &config.schedule(), None);
    let cuts: Vec<Vec<_>> = plan.cuts.iter_mut().map(std::mem::take).collect();
    let bodies = Bodies::of(&plan, true, &drawing::bodywork::threads, None);
    for (mut body, cuts) in bodies.pieces.into_iter().zip(cuts) {
        let counts = |body: &bodies::PieceBody| {
            let indoor = body.built.indoor.as_ref();
            (body.built.counts(), indoor.map(|indoor| indoor.counts()))
        };
        println!("piece {}, cut: {:?}", body.piece, counts(&body));
        for cut in cuts {
            let begun = std::time::Instant::now();
            cut.tear(&mut body.built);
            println!("  torn in {:?}: {:?}", begun.elapsed(), counts(&body));
        }
    }
}

#[test]
fn a_collapsing_deck_falls_breaks_up_and_rains_its_planks() {
    let config = config("steamer", 2, true);
    let schedule = config.schedule();
    let collapsed = first_tick(&schedule, EventKind::PlatformCollapsed);
    assert!(collapsed > 0, "a deck of hers collapses");
    let mut alone = Alone::new(&config, collapsed - Ticks::RATE);
    let mut standing_at = Vec::new();
    through(&mut alone, collapsed - 1, off_her(), |_, frame| {
        assert!(
            frame.chunks.is_empty() && frame.splinters.is_empty(),
            "nothing yet"
        );
        standing_at = frame.decks.iter().map(|deck| deck.node).collect();
        for deck in &frame.decks {
            assert!(deck.rim && !deck.torn && !deck.loose, "standing whole");
        }
    });
    let (mut chunks, mut splinters, mut blinked) = (0, 0, false);
    through(
        &mut alone,
        collapsed + 3 * Ticks::RATE,
        off_her(),
        |_, frame| {
            chunks = chunks.max(frame.chunks.len());
            splinters = splinters.max(frame.splinters.len());
            blinked |= frame.decks.iter().any(|deck| deck.lit);
        },
    );
    let plan = alone.plan();
    assert!(!plan.decks.is_empty());
    assert!(chunks > 0, "its planks fall");
    eprintln!("splinters at most {splinters}, blinked {blinked}");
    let frame = &alone.show.scene.frame;
    let down: Vec<_> = frame
        .decks
        .iter()
        .filter(|deck| plan.decks[deck.deck].at <= collapsed)
        .collect();
    assert!(!down.is_empty(), "the deck");
    for deck in down {
        let breaks = alone.show.scene.wrecks()[deck.deck].breaks;
        assert!(
            !breaks || (deck.torn && deck.loose && !deck.rim),
            "broken up"
        );
        assert!(
            deck.node.w_axis.y < standing_at[deck.deck].w_axis.y - 0.5,
            "come down to the floor beneath"
        );
    }

    // Her body without it, the deck drawn apart.
    let bodies = Bodies::of(&plan, true, &drawing::bodywork::threads, None);
    assert_eq!(bodies.decks.len(), plan.decks.len());
    for deck in &bodies.decks {
        let indoor = deck.rim.indoor.as_ref().is_some_and(|b| !b.is_empty());
        assert!(!deck.rim.is_empty() || indoor, "its rim drawn");
    }
    assert!(plan.apart[0].platforms.contains(&plan.decks[0].index));
}

#[test]
fn the_same_sinking_shows_the_same() {
    let config = config("trawler", 1701, true);
    let hit = config.schedule().hit_tick();
    let run = || {
        let mut alone = Alone::new(&config, hit - 2);
        let eye = Eye {
            at: Vec3::new(20.0, 12.0, 30.0),
            looking: Vec3::new(0.0, -0.3, -1.0).normalize(),
            seat: None,
        };
        let mut seen = Vec::new();
        through(&mut alone, hit + 2 * Ticks::RATE, eye, |_, frame| {
            seen.push((
                frame.sprites.clone(),
                frame.splinters.clone(),
                frame.rents.clone(),
                frame.flotsam.len(),
                frame.fires.clone(),
            ));
        });
        seen
    };
    let (one, other) = (run(), run());
    assert!(one.iter().any(|(sprites, ..)| !sprites.is_empty()));
    assert!(one == other, "the same frames");
}

#[test]
fn her_fires_burn_near_the_eye_and_go_out_as_she_floods() {
    let config = config("freighter", 1656700529, true);
    let mut alone = Alone::new(&config, 10);
    alone.step(off_her());
    let plan = alone.plan();
    assert!(!plan.fires.is_empty(), "her boilers' fires");
    let by = at_point(&alone, plan.fires[0].mouth);
    let frame = alone.step(by);
    assert!(
        frame
            .fires
            .iter()
            .any(|lit| lit.fire == 0 && lit.level > 0.5),
        "lit before the eye"
    );
    let lights: Vec<_> = gpu::fire_lights(frame).collect();
    let open = |fire: &&scene::FireShown| {
        let front = fire.front.expect("a front, but in a film");
        front.1 == drawing::machinery_fittings::FIRED_FRONT
    };
    let open = frame.fires.iter().filter(open).count();
    assert!(open > 0, "a firing door open");
    assert_eq!(
        lights.len(),
        frame.fires.len() * 2 + open,
        "a spot and a wash each, and a beam out of each open door"
    );
    let ids: std::collections::HashSet<u64> = lights.iter().map(|light| light.id).collect();
    assert_eq!(ids.len(), lights.len(), "each its own");
    assert!(lights
        .iter()
        .all(|light| light.layers == shoal_render::LAYER_INSIDE));

    // Near her end, the sea has put her fires out.
    let end = config.schedule().end_tick();
    let lit = plan
        .fires
        .iter()
        .filter(|fire| {
            let mut late = Alone::new(&config, end - 3);
            late.step(off_her());
            let by = at_point(&late, fire.mouth);
            late.step(by);
            !late.step(by).fires.is_empty()
        })
        .count();
    assert!(
        lit < plan.fires.len(),
        "the sea puts fires out: {lit} of {} lit",
        plan.fires.len()
    );
}

#[test]
fn a_bot_match_shows_her_sinking() {
    let config = config("trawler", 1701, true);
    let runner = bots::bots_only(&config, None);
    let mut game = MatchLoop::of(runner, 0, Arc::new(Mutex::new(Wish::default())), None);
    let mut show = SinkingShow::new(&config, plan::bergs());
    game.sinking = Some(show.ticker());
    let hit = config.schedule().hit_tick();
    let (mut sprites, mut berg) = (0, false);
    while !game.done() && game.runner().tick() < hit + 10 * Ticks::RATE {
        game.step();
        let (then, now) = (&game.then, &game.now);
        let camera = crate::view::eye(
            then,
            now,
            0,
            now.seats[0].facing,
            0.0,
            crate::view::EYE_HEIGHT,
            1.0,
        );
        let eye = Eye {
            at: camera.position,
            looking: camera.forward(),
            seat: Some(0),
        };
        show.show(then, now, 0.5, eye);
        sprites = sprites.max(show.scene.frame.sprites.len());
        berg |= show.scene.frame.iceberg.is_some();
    }
    let plan = show.scene.plan().expect("her plan");
    assert_eq!(plan.pieces(), 1, "a trawler stays whole");
    assert!(game.now.tick > hit, "struck: tick {}", game.now.tick);
    assert!(sprites > 0, "her sinking seen");
    assert!(berg, "the iceberg drawn");
    assert!(show.scene.rents.count() > 0, "her side torn");
}

#[test]
fn a_step_taken_before_its_tick_is_drawn_clears_nothing() {
    let config = config("trawler", 1701, true);
    let hit = config.schedule().hit_tick();
    let mut alone = Alone::new(&config, hit - 2);
    through(&mut alone, hit + Ticks::RATE, off_her(), |_, _| {});
    let (grains, ..) = alone.show.scene.counts();
    assert!(grains > 0);

    // Cues are taken while the frame still draws the tick before (ADR 0007): held, not sought.
    let (then, now) = (alone.then.clone(), alone.now.clone());
    let next = seen(&alone.schedule, now.tick + 1);
    let events = alone.schedule.events_at(next.tick);
    alone.tick.on_tick(&now, &next, &events);
    alone.show.show(&then, &now, 0.0, off_her());
    let (held, ..) = alone.show.scene.counts();
    assert!(held > 0, "nothing cleared: {grains} grains, {held} held");
    assert!(alone.show.scene.rents.count() > 0, "her rents kept");
}

#[test]
fn what_she_threw_comes_down_after_her_matchs_last_tick() {
    let config = config("trawler", 1701, true);
    let hit = config.schedule().hit_tick();
    let mut alone = Alone::new(&config, hit - 2);
    through(&mut alone, hit + Ticks::RATE / 2, off_her(), |_, _| {});
    let mut stands = |ran_on: f64| {
        alone.show.scene.ran_on = ran_on;
        alone.show.show(&alone.then, &alone.now, 1.0, off_her());
        alone.show.scene.counts().0
    };
    let thrown = stands(0.0);
    assert!(thrown > 0);
    assert_eq!(stands(0.0), thrown, "a paused match holds them");
    let left = (1..=600)
        .map(|frame| stands(f64::from(frame) / 30.0))
        .last();
    assert!(
        left.is_some_and(|left| left * 4 < thrown),
        "{thrown} thrown, {left:?} up 20 s on"
    );
}

/// A free eye by either half of her: her water and her rooms' sound are that half's.
#[test]
fn a_flown_eye_is_on_the_piece_of_her_it_is_nearest() {
    let config = config("freighter", 1656700529, true);
    let schedule = config.schedule();
    let parted = first_tick(&schedule, EventKind::HullParted) + 4 * Ticks::RATE;
    let on = |tick: i32, piece: i32, x: f64| {
        let mut now = seen(&schedule, tick);
        now.config = Some(Arc::clone(&config));
        let ship = scene::piece_matrix(&now, &now, piece, 1.0);
        let mut view = crate::match_view::MatchView::new();
        view.game = Some(crate::seen::Shown {
            then: now.clone(),
            now,
            local_seat: -1,
            alpha: 1.0,
            wish: Arc::default(),
        });
        view.piece_under(ship.transform_point3(Vec3::new(x as f32, 2.0, 1.0)))
    };
    assert_eq!(on(schedule.hit_tick(), 0, 0.0), 0, "whole");
    let standing = schedule.pose_at(parted).standing.clone();
    assert!(standing.len() > 1, "she has parted");
    for piece in standing {
        let span = schedule.span_of(piece);
        let middle = (span.x.max(-60.0) + span.y.min(60.0)) * 0.5;
        assert_eq!(on(parted, piece, middle), piece);
    }
}

/// Minimised as a room bursts, the window drops its oldest steps, never what stays torn.
#[test]
fn a_room_burst_while_nothing_was_drawn_is_found_torn() {
    let config = config("trawler", 1, false);
    let schedule = config.schedule();
    let burst = schedule.bursts().first().expect("a room bursts").clone();
    let mut alone = Alone::new(&config, burst.at - 2);
    alone.step(off_her());
    let laid = alone.show.scene.rents.count();
    for _ in 0..5 * Ticks::RATE {
        let next = seen(&schedule, alone.now.tick + 1);
        alone.then = std::mem::replace(&mut alone.now, next);
        let events = schedule.events_at(alone.now.tick);
        alone.tick.on_tick(&alone.then, &alone.now, &events);
    }
    alone.step(off_her());
    let torn = alone.show.scene.rents.count();
    assert!(torn > laid, "{laid} rents before it burst, {torn} after");
}

fn sound(mesh: &shoal_render::MeshData) -> bool {
    mesh.indices.len().is_multiple_of(3)
        && mesh
            .indices
            .iter()
            .all(|&i| (i as usize) < mesh.vertices.len())
        && mesh
            .vertices
            .iter()
            .all(|v| Vec3::from(v.pos).is_finite() && Vec3::from(v.normal).is_finite())
}

#[test]
fn her_water_inside_is_made_again_every_tick_as_she_floods() {
    let config = config("trawler", 1701, true);
    let schedule = config.schedule();
    let hit = schedule.hit_tick();
    let mut alone = Alone::new(&config, hit - 1);
    let (mut most_sheets, mut most_pours, mut changed) = (0, 0, 0);
    let mut last = Vec::new();
    let end = (hit + 60 * Ticks::RATE).min(schedule.end_tick());
    while alone.now.tick < end {
        alone.step(off_her());
        let water = &alone.show.scene.water;
        assert!(!water.drawn.is_empty(), "her whole ship's water drawn");
        let mut sheets = 0;
        let mut pours = 0;
        for &(piece, matrix) in &water.drawn {
            assert!(matrix.is_finite());
            let meshes = &water.meshes[piece];
            assert_eq!(meshes.sheets.len(), drawing::inner_water::PAINTS);
            assert_eq!(meshes.pours.len(), water::POURS);
            for mesh in meshes.sheets.iter().chain(&meshes.pours) {
                assert!(sound(mesh), "a sound mesh at tick {}", alone.now.tick);
            }
            sheets += meshes.sheets.iter().map(|m| m.indices.len()).sum::<usize>();
            pours += meshes.pours.iter().map(|m| m.indices.len()).sum::<usize>();
        }
        let now: Vec<usize> = water.meshes[0]
            .sheets
            .iter()
            .map(|m| m.vertices.len())
            .collect();
        if now != last {
            changed += 1;
            last = now;
        }
        most_sheets = most_sheets.max(sheets);
        most_pours = most_pours.max(pours);
    }
    println!("water: {most_sheets} sheet indices, {most_pours} pour indices, {changed} changes");
    assert!(most_sheets > 0, "water stands in her cells");
    assert!(most_pours > 0, "water pours through her openings");
    assert!(
        changed > 10,
        "her water's mesh changes as she floods: {changed}"
    );
}

#[test]
fn a_mesh_split_by_paint_keeps_only_its_own_corners() {
    let corner = |x: f32| shoal_render::Vertex {
        pos: [x, 0.0, 0.0],
        ..Default::default()
    };
    let vertices: Vec<_> = (0..6).map(|i| corner(i as f32)).collect();
    let parts = vec![vec![4, 5, 3], Vec::new(), vec![0, 1, 2, 2, 1, 4]];
    let mut out = Vec::new();
    water::split(&vertices, &parts, &mut out);
    assert_eq!(out.len(), 3);
    let xs = |m: &shoal_render::MeshData| m.vertices.iter().map(|v| v.pos[0]).collect::<Vec<_>>();
    assert_eq!(xs(&out[0]), [4.0, 5.0, 3.0]);
    assert_eq!(out[0].indices, [0, 1, 2]);
    assert!(out[1].vertices.is_empty() && out[1].indices.is_empty());
    assert_eq!(xs(&out[2]), [0.0, 1.0, 2.0, 4.0]);
    assert_eq!(out[2].indices, [0, 1, 2, 2, 1, 3]);
    // Reused: what was there goes.
    water::split(&vertices, &parts[..1], &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].indices, [0, 1, 2]);
}

#[test]
fn a_pour_is_bent_out_by_its_throw_and_drawn_from_both_faces() {
    use drawing::inner_pours::{Placed, Shape};
    let fall = Placed {
        shape: Shape::Fall,
        opening: 0,
        at: sim::Vec3::new(10.0, 2.0, 0.0),
        right: sim::Vec3::new(0.0, 0.0, 1.0),
        up: sim::Vec3::new(0.0, 1.0, 0.0),
        forward: sim::Vec3::new(-1.0, 0.0, 0.0),
        size: sim::Vec3::new(0.8, 2.0, 1.0),
        extent: [0.8, 2.0],
        strength: 1.0,
        thrown: sim::Vec3::new(0.0, 0.0, 0.5),
        room: drawing::pour_plan::ANYWHERE,
        outdoor: false,
    };
    let froth = Placed {
        shape: Shape::Patch,
        outdoor: true,
        ..fall
    };
    let mut out = Vec::new();
    water::pour_meshes(&[fall, froth], &mut out);
    assert_eq!(out.len(), water::POURS);
    let sheet = &out[water::FALL];
    let (corners, _, triangles) = drawing::inner_pours::fall();
    assert_eq!(sheet.vertices.len(), corners.len() * 2, "both faces");
    assert_eq!(sheet.indices.len(), triangles.len() * 2);
    assert!(sound(sheet));
    // Its top edge hangs where it leaves, its foot thrown out along its forward (-x) by 0.5.
    let xs: Vec<f32> = sheet.vertices.iter().map(|v| v.pos[0]).collect();
    let top = sheet
        .vertices
        .iter()
        .map(|v| v.pos[1])
        .fold(f32::MIN, f32::max);
    assert!((top - 3.0).abs() < 1e-5);
    assert!(xs.iter().any(|&x| (x - 10.0).abs() < 1e-5));
    assert!(xs.iter().any(|&x| (x - 9.5).abs() < 1e-5));
    assert!(
        out[water::FROTH].indices.is_empty(),
        "froth in the open air"
    );
    // A patch of froth is a grid, its flow spreading out from its middle (ADR 0055).
    let pieces = drawing::inner_pours::FROTH_PIECES;
    assert_eq!(
        out[water::FROTH + water::OUTDOOR].indices.len(),
        pieces * pieces * 6
    );
    assert!(out[water::FALL + water::OUTDOOR].indices.is_empty());
}

fn first_fall(schedule: &SinkSchedule) -> Option<sim::funnel_fall::FunnelFall> {
    schedule.pose_at(schedule.end_tick()).falls.first().cloned()
}

#[test]
fn a_funnel_turns_about_its_rim_to_lie_where_it_rests() {
    let config = config("steamer", 1701, true);
    let schedule = config.schedule();
    let fall = first_fall(&schedule).expect("her funnel falls");
    let foot = fall.fitting.base.y + 1.0;
    let rim = sim::funnel_rest::FunnelRest::rim(&fall, foot);
    let rim = Vec3::new(rim.x as f32, rim.y as f32, rim.z as f32);
    let top = Vec3::new(
        fall.fitting.base.x as f32,
        (fall.fitting.base.y + fall.fitting.height) as f32,
        fall.fitting.base.z as f32,
    );
    let before = scene::funnel_turned(&fall, fall.warned_at as f64 - 1.0, 90.0, foot);
    assert!(
        before.abs_diff_eq(Mat4::IDENTITY, 1e-6),
        "upright before its creak"
    );
    let creaking = scene::funnel_turned(&fall, fall.falls_at as f64, 90.0, foot);
    let landed = scene::funnel_turned(&fall, fall.lands_at as f64 + 5.0, 90.0, foot);
    for turned in [creaking, landed] {
        assert!(
            turned.transform_point3(rim).abs_diff_eq(rim, 1e-4),
            "about its rim"
        );
    }
    let along = Vec3::new(fall.along.x as f32, 0.0, fall.along.y as f32);
    let leant = creaking.transform_point3(top) - top;
    assert!(leant.dot(along) > 0.0, "leaning the way it falls");
    let lies = landed.transform_point3(top);
    assert!(
        (lies.y - rim.y).abs() < fall.fitting.radius as f32 + 0.05,
        "lying flat at its foot: {lies}"
    );
    assert!(
        (lies - rim).dot(along) > top.y - foot as f32 - 0.1,
        "out along its fall"
    );
    let half = scene::funnel_turned(
        &fall,
        0.5 * (fall.falls_at + fall.lands_at) as f64,
        90.0,
        foot,
    );
    assert!(
        half.transform_point3(top).y > lies.y,
        "not down before it lands"
    );
}

#[test]
fn her_falling_funnel_is_drawn_apart_from_her_body() {
    let config = config("steamer", 1701, true);
    let schedule = config.schedule();
    let fall = first_fall(&schedule).expect("her funnel falls");
    let mut alone = Alone::new(&config, fall.warned_at - 3);
    alone.step(off_her());
    let plan = alone.plan();
    let index = plan
        .funnels
        .iter()
        .position(|f| f.fall.fitting.name == fall.fitting.name)
        .expect("planned");
    let funnel = &plan.funnels[index];
    assert!(plan.redraws_body(), "her body redrawn without it");
    assert!(plan.apart[0].blockers.contains(&funnel.blocker));
    let blocker = &plan.layouts[0].blockers[funnel.blocker];
    let meshes = bodies::funnel_meshes(&plan.layouts[0], None, blocker, funnel.foot);
    assert!(!meshes.standing.is_empty());
    let shown = |alone: &Alone| {
        *alone
            .show
            .scene
            .frame
            .funnels
            .iter()
            .find(|f| f.funnel == index)
            .expect("shown")
    };
    let upright = shown(&alone);
    assert!(upright.standing.abs_diff_eq(upright.piece, 1e-5));
    through(
        &mut alone,
        fall.lands_at + Ticks::RATE,
        off_her(),
        |_, _| {},
    );
    let down = shown(&alone);
    let top = Vec3::new(
        blocker.centre.x as f32,
        blocker.top as f32,
        blocker.centre.y as f32,
    );
    let in_ship = down.piece.inverse() * down.standing;
    let tick = alone.now.tick as f64;
    let rested = scene::funnel_turned(&funnel.fall, tick, funnel.rest, funnel.foot);
    assert!(in_ship.abs_diff_eq(rested, 1e-3), "where it rests");
    assert!(funnel.rest > scene::LEAN_DEG && funnel.rest <= 90.0);
    let lies = in_ship.transform_point3(top);
    assert!(lies.y < top.y - 0.2, "come down: {lies} from {top}");
    let along = Vec3::new(fall.along.x as f32, 0.0, fall.along.y as f32);
    assert!((lies - top).dot(along) > 1.0, "over the way it falls");
}

#[test]
fn her_plating_is_wet_to_the_sea_s_reach_and_her_inside_dry() {
    use shoal_render::{LAYER_INSIDE, LAYER_NO_SEA, LAYER_OPEN_AIR};
    let outside = water::sea_wet(LAYER_OPEN_AIR);
    assert_eq!(outside.amount, 1.0);
    assert!(outside.sea, "wet against the sea drawn");
    assert!((outside.below - 0.6).abs() < 1e-6);
    assert_eq!(
        water::sea_wet(LAYER_INSIDE | LAYER_NO_SEA),
        shoal_render::Wet::DRY
    );
}

#[test]
fn the_swell_ridden_is_the_oceans() {
    // With no sharp crests no shift: the ocean's own sum of sines.
    let ocean = shoal_render::OceanSettings {
        choppiness: 0.0,
        ..Default::default()
    };
    let swell = swell_of(&ocean);
    assert_eq!(swell.waves.len(), ocean.waves().len());
    // Every wave of the ocean's first cascade fits the swell's shares (ADR 0033).
    assert_eq!(drawing::swell::MAX_WAVES, shoal_render::MAX_WAVES);
    for step in 0..20 {
        let at = glam::Vec2::new(step as f32 * 3.7 - 30.0, step as f32 * -1.3);
        let t = step as f32 * 0.9;
        assert!((swell.height(at, t) - ocean.height_at(at, t)).abs() < 1e-4);
    }
}

#[test]
fn wreckage_thrown_from_her_rides_the_swell_drawn_and_splashes_in() {
    let config = config("steamer", 2, true);
    let schedule = config.schedule();
    let collapsed = first_tick(&schedule, EventKind::PlatformCollapsed);
    let mut alone = Alone::new(&config, collapsed - 2);
    let swell = swell_of(&shoal_render::OceanSettings::default());
    let (mut thrown, mut foam_before, mut foam_after) = (false, 0, 0);
    while alone.now.tick < collapsed + 6 * Ticks::RATE {
        let t = (alone.now.tick + 1) as f32 / Ticks::RATE as f32;
        alone.show.scene.set_sea(Some(swell.clone()), t);
        let frame = alone.step(off_her());
        if frame.flotsam.is_empty() {
            foam_before = foam_before.max(frame.foam.len());
        } else {
            thrown = true;
            foam_after = foam_after.max(frame.foam.len());
        }
    }
    assert!(thrown, "pieces thrown overboard");
    assert!(foam_after > foam_before, "foam lying where they came down");
    let t = alone.now.tick as f32 / Ticks::RATE as f32;
    let eye = off_her().at;
    for (_, at) in &alone.show.scene.frame.flotsam {
        let at = at.w_axis;
        // The waves drawn round it from the eye.
        let xz = glam::Vec2::new(at.x, at.z);
        let shares = swell.shares(Some(xz.distance(glam::Vec2::new(eye.x, eye.z))));
        let sea = swell.face(xz, t, &shares).height;
        assert!(
            (at.y - sea).abs() < 0.15,
            "afloat on the swell: {} to {sea}",
            at.y
        );
    }
}

#[test]
fn her_bow_throws_the_sea_off_as_she_goes() {
    let config = config("steamer", 2, false);
    let mut alone = Alone::new(&config, 200);
    let mut swell = swell_of(&shoal_render::OceanSettings::default());
    let plan = SinkingPlan::of(&config, &config.schedule(), plan::bergs().as_deref());
    let berg = plan.iceberg.expect("a berg");
    let bow = |frame: &Frame| {
        let clots = frame.sprites.iter();
        clots
            .filter(|s| s.look == drawing::sprites::SpriteLook::Clot)
            .count()
    };
    let mut most = 0;
    for _ in 0..240 {
        let t = (alone.now.tick + 1) as f32 / Ticks::RATE as f32;
        swell.going = berg.stream(f64::from(alone.now.tick)).going;
        alone.show.scene.set_sea(Some(swell.clone()), t);
        most = most.max(bow(alone.step(off_her())));
    }
    assert!(most > 20, "{most} clots off her bow");
}

#[test]
fn her_track_is_her_pose_and_tells_how_she_settles() {
    // The Titanic at the looks' sinking shot's tick, down by the head.
    let config = config("titanic", 1, false);
    let schedule = config.schedule();
    let clock = std::time::Instant::now();
    let track = plan::Track::of(&schedule);
    let made = clock.elapsed();
    assert!(!track.places.is_empty());
    for tick in [0, 3000, 9000] {
        let (at, turn) = crate::view::parts(&schedule.pose_at(tick).transform);
        let (t_at, t_turn) = track.at(tick as f64).expect("a place");
        assert!((at - t_at).length() < 1e-6, "tick {tick}: {at} {t_at}");
        assert!(turn.dot(t_turn).abs() > 1.0 - 1e-9, "tick {tick}");
    }
    let tick = 9000;
    let ship = {
        let (at, turn) = crate::view::parts(&schedule.pose_at(tick).transform);
        crate::view::matrix(at, turn)
    };
    let afloat = crate::afloat::HullPlan::of(&config.ship)
        .afloat(ship, Some((&track, tick as f64)))
        .expect("her plan");
    let speed = |x: f32| {
        let p = ship.transform_point3(Vec3::new(x, 0.0, 0.0));
        (p - afloat.moved.transform_point3(p)) / afloat.span
    };
    let (bow, stern) = (speed(afloat.fore), speed(afloat.aft));
    println!(
        "track of {} places made in {made:?}; at tick {tick} her bow moves {bow} m/s, her stern {stern} m/s",
        track.places.len()
    );
    assert!(bow.y < 0.0, "her bow goes down: {bow}");
    // The foam's CHURN_FULL is tuned to how fast her ends go down, a minute at a time.
    let plan = crate::afloat::HullPlan::of(&config.ship);
    let speeds: Vec<String> = (1..=schedule.end_tick() / 1800)
        .map(|minute| {
            let tick = minute * 1800;
            let (at, turn) = crate::view::parts(&schedule.pose_at(tick).transform);
            let ship = crate::view::matrix(at, turn);
            let a = plan.afloat(ship, Some((&track, tick as f64))).unwrap();
            let down = |x: f32| {
                let p = ship.transform_point3(Vec3::new(x, 0.0, 0.0));
                (p - a.moved.transform_point3(p)).y / a.span
            };
            format!("{minute}m {:.3}/{:.3}", down(a.fore), down(a.aft))
        })
        .collect();
    println!("bow/stern m/s by minute: {}", speeds.join(", "));
}

#[test]
fn her_watertight_doors_slide_shut_after_the_hit() {
    let config = config("steamer", 1701, true);
    let structure = config.ship.structure.clone().expect("her structure");
    let doors: Vec<_> = structure
        .openings
        .iter()
        .filter(|door| door.shuts_at_hit)
        .collect();
    assert_eq!(doors.len(), 2, "the steamer's two watertight doors");
    let hit = config.schedule().hit_tick();
    let mut alone = Alone::new(&config, hit - 2);
    assert!(
        alone.step(off_her()).leaves.is_empty(),
        "open before the hit"
    );
    let mut most = 0;
    let mut widest = 0.0f32;
    through(&mut alone, hit + 30 * Ticks::RATE, off_her(), |_, frame| {
        most = most.max(frame.leaves.len());
        for (at, _) in &frame.leaves {
            let (size, ..) = at.to_scale_rotation_translation();
            widest = widest.max(size.x.max(size.z));
        }
    });
    assert_eq!(most, doors.len(), "each door's leaf drawn once it shuts");
    let doorway = doors
        .iter()
        .map(|door| door.size.x.max(door.size.z) as f32)
        .fold(0.0, f32::max);
    assert!(
        widest > 0.0 && widest <= doorway + 1e-3,
        "a leaf no wider than its doorway: {widest} of {doorway}"
    );
}

/// A trawler's working deck is one of her cells under the sky: lit by day there, not black.
#[test]
fn a_seat_in_an_open_well_is_lit_by_the_open_sky() {
    use sim::sinking::flood_cell::CellKind;
    for ship in ["trawler"] {
        let config = config(ship, 1701, true);
        let pose = config.schedule().pose_at(0);
        let cells = pose.cells.as_ref().expect("her cells").structure();
        let (mut wells, mut rooms) = (0, 0);
        for cell in &cells.cells {
            let middle = (cell.low + cell.high) * 0.5;
            if pose.cell_at(middle) < 0 {
                continue;
            }
            let well = cells.cells[pose.cell_at(middle) as usize].kind == CellKind::OpenWell;
            assert_eq!(
                crate::people::covered(&pose, None, middle),
                !well,
                "{ship} {}",
                cell.name
            );
            wells += usize::from(well);
            rooms += usize::from(!well);
        }
        assert!(
            wells > 0 && rooms > 0,
            "{ship}: {wells} wells, {rooms} rooms"
        );
    }
}

/// Feet on her open deck, a rounding into the cell below: your arms went black for 3 frames.
#[test]
fn a_seat_on_the_roof_of_a_cell_is_under_the_sky() {
    use sim::sinking::flood_cell::CellKind;
    use sim::Vec3;
    let config = config("titanic", 1701, true);
    let pose = config.schedule().pose_at(0);
    let cells = pose.cells.as_ref().expect("her cells").structure();
    let mut roofs = 0;
    for cell in &cells.cells {
        let middle = (cell.low + cell.high) * 0.5;
        let feet = Vec3::new(middle.x, cell.high.y - 1e-9, middle.z);
        let under = pose.cell_at(feet);
        let sky = Vec3::new(middle.x, cell.high.y + 1.0, middle.z);
        if under < 0
            || cells.cells[under as usize].kind == CellKind::OpenWell
            || pose.cell_at(sky) >= 0
        {
            continue;
        }
        assert!(crate::people::covered(&pose, None, feet), "{}", cell.name);
        assert!(
            !crate::people::stands_covered(&pose, None, feet),
            "standing on {}",
            cell.name
        );
        roofs += 1;
    }
    assert!(roofs > 0, "a deck open to the sky");
}

/// The owner's arms went black by day on her A deck's promenade: in a cell, under her eaves.
#[test]
fn a_seat_on_her_roofed_promenade_is_lit_by_the_sky() {
    use sim::Vec3;
    let config = config("titanic", 1701, true);
    let pose = config.schedule().pose_at(0);
    let indoors = drawing::inside::Indoors::of(&config.ship);
    let feet = Vec3::new(60.38, 5.5, 9.69);
    assert!(
        crate::people::stands_covered(&pose, None, feet),
        "in her A deck's cell"
    );
    assert!(!crate::people::stands_covered(
        &pose,
        indoors.as_ref(),
        feet
    ));
    let quarters = Vec3::new(54.64, 8.38, 3.45);
    assert!(
        crate::people::stands_covered(&pose, indoors.as_ref(), quarters),
        "in her officers' quarters"
    );
}

#[test]
fn her_waterline_plan_is_never_shallower_than_her_hull() {
    for ship in [
        "titanic",
        "steamer",
        "trawler",
        "barque",
        "ferry",
        "freighter",
    ] {
        let config = config(ship, 1, true);
        let shell = drawing::hull_shape::HullShape::of(&config.ship);
        let a = crate::afloat::HullPlan::of(&config.ship)
            .afloat(glam::Mat4::IDENTITY, None)
            .expect("her plan");
        // As sea_contact.wgsl's hull_section reads it.
        let read = |values: &[f32; shoal_render::HULL_STATIONS], x: f64| {
            let last = (shoal_render::HULL_STATIONS - 1) as f64;
            let s = ((x - a.aft as f64) / (a.fore - a.aft) as f64).clamp(0.0, 1.0) * last;
            let i = (s.floor() as usize).min(shoal_render::HULL_STATIONS - 2);
            let f = s - i as f64;
            values[i] as f64 + (values[i + 1] - values[i]) as f64 * f
        };
        for &x in &shell.stations {
            let (keel, sheer) = (shell.keel(x), shell.sheer(x));
            if keel.is_finite() {
                assert!(
                    read(&a.keel, x) <= keel + 1e-3,
                    "{ship} at {x:.2}: keel {:.2} over her {keel:.2}",
                    read(&a.keel, x)
                );
            }
            if sheer.is_finite() {
                assert!(
                    read(&a.sheer, x) >= sheer - 1e-3,
                    "{ship} at {x:.2}: sheer {:.2} under her {sheer:.2}",
                    read(&a.sheer, x)
                );
            }
        }
    }
}
