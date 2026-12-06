//! Her sinking as the window would draw it, on the CPU: the sinking alone stepped tick by tick
//! through the match thread's half and shown a frame a tick, and a bot match played with it.

use super::scene::{Eye, Frame};
use super::*;
use crate::match_loop::{MatchLoop, Seen, Wish};
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_state::MatchPhase;
use sim::sim_event::EventKind;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::ticks::Ticks;

/// A match as `bots::config` makes one, her sinking on the fast clock where asked.
fn config(ship: &str, seed: u64, fast: bool) -> Arc<MatchConfig> {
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
    let mut problems = Vec::new();
    RunMatch::chosen_config(&args, &mut problems)
        .unwrap_or_else(|| panic!("no match: {}", problems.join("; ")))
}

fn first_tick(schedule: &SinkSchedule, kind: EventKind) -> i32 {
    (schedule.hit_tick().max(0)..=schedule.end_tick())
        .find(|&tick| schedule.events_at(tick).iter().any(|e| e.kind == kind))
        .unwrap_or(-1)
}

/// What a tick of her sinking alone shows: her pose, no seat aboard.
fn seen(schedule: &SinkSchedule, tick: i32) -> Seen {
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
        ending: Default::default(),
        end_tick: schedule.end_tick(),
    }
}

/// Her sinking alone, stepped on the match thread's half and shown on the window's.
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

    /// One tick on, shown at its newer tick from an eye.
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

/// An eye off her quarter, looking at her.
fn off_her() -> Eye {
    Eye {
        at: Vec3::new(-40.0, 15.0, 40.0),
        looking: Vec3::new(1.0, -0.3, -1.0).normalize(),
        seat: None,
    }
}

/// Steps her alone from one tick to another, a frame a tick, handing each frame to `look`.
fn through(alone: &mut Alone, to: i32, eye: Eye, mut look: impl FnMut(i32, &Frame)) {
    while alone.now.tick < to {
        let tick = alone.now.tick + 1;
        let frame = alone.step(eye);
        look(tick, frame);
    }
}

/// An eye standing at a ship point of her whole ship as drawn now.
fn at_point(alone: &Alone, point: sim::Vec3) -> Eye {
    let ship = scene::piece_matrix(&alone.then, &alone.now, 0, 1.0);
    Eye {
        at: ship.transform_point3(Vec3::new(point.x as f32, point.y as f32, point.z as f32)),
        looking: Vec3::X,
        seat: None,
    }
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
    let bodies = Bodies::of(&plan, &drawing::bodywork::threads);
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
        assert!(
            (!cut_aft || low >= span.x as f32 - 1.0) && (!cut_fore || high <= span.y as f32 + 1.0),
            "piece {} from {low} to {high} within {span:?}",
            body.piece
        );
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
    let bodies = Bodies::of(&plan, &drawing::bodywork::threads);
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
    assert_eq!(
        lights.len(),
        frame.fires.len() * 2,
        "a spot and a wash each"
    );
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
    let mut show = SinkingShow::new(&config, plan::read_bergs(&crate::kit::models_dir()));
    game.sinking = Some(show.ticker());
    let hit = config.schedule().hit_tick();
    let (mut sprites, mut berg) = (0, false);
    while !game.runner.is_over() && game.runner.tick() < hit + 10 * Ticks::RATE {
        game.step();
        let (then, now) = (&game.then, &game.now);
        let camera = crate::view::eye(then, now, 0, now.seats[0].facing, 0.0, 1.0);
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
    assert!(!plan.redraws_body(), "a trawler stays whole");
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

    // The match thread steps on and its cues are taken while the frame still draws the tick
    // before, at its start (ADR 0007): held there, not sought back.
    let (then, now) = (alone.then.clone(), alone.now.clone());
    let next = seen(&alone.schedule, now.tick + 1);
    let events = alone.schedule.events_at(next.tick);
    alone.tick.on_tick(&now, &next, &events);
    alone.show.show(&then, &now, 0.0, off_her());
    let (held, ..) = alone.show.scene.counts();
    assert!(held > 0, "nothing cleared: {grains} grains, {held} held");
    assert!(alone.show.scene.rents.count() > 0, "her rents kept");
}
