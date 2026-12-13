//! ShapeStockTests (Godot tests/unit/core/test_shape_stock.gd): what every reader of a match
//! builds of her alike is built once and shared, each still on its own Surfaces; a ShapeWarmer
//! foresees her where PoseAt has her. On the weak hull, built as MatchSim builds it.

use crate::common;

use std::any::Any;
use std::sync::{Arc, OnceLock};

use common::{deck, matches, sinking};
use sim::ai::bot_floors::{FrameKit, WalkKit};
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::ai::walk_graph::WalkGraph;
use sim::faces::Up;
use sim::match_jump::MatchJump;
use sim::shape_stock::Stocked;
use sim::shape_warmer::Rest;
use sim::sinking::cell_map::CellMap;
use sim::{
    BrawlRules, Faces, MatchConfig, MatchRunner, MatchSim, Pieces, ShapeStock, ShapeWarmer, Shared,
    ShipLayout, SinkSchedule, SpatialIndex, Surfaces, Vec2, Vec3,
};

const DECK_UP: i32 = Up::Deck as i32;

/// What the Godot suite reads of a match of the weak hull: her layout, schedule, faces and stock.
struct Match {
    ship: Arc<ShipLayout>,
    rules: Arc<BrawlRules>,
    schedule: Arc<SinkSchedule>,
    shapes: Arc<ShapeStock>,
    faces: Shared<Faces>,
}

impl Match {
    fn new() -> Match {
        let config = sinking::breaking(1, None);
        let ship = Arc::clone(&config.ship);
        let rules = Arc::new(deck::rules());
        let schedule = config.schedule();
        let shapes = Arc::new(ShapeStock::new());
        let like = ShapeStock::deck_of(&shapes, &ship, &deck::grid());
        let surfaces = Surfaces::new(Arc::clone(&ship), None, Some(&like));
        let turns = sinking::sea().capsized_movement;
        let faces = Faces::new(
            Arc::clone(&ship),
            Shared::new(surfaces),
            rules.brace_holds_to,
            turns,
            Some(Arc::clone(&shapes)),
            0,
        );
        Match {
            ship,
            rules,
            schedule,
            shapes,
            faces: Shared::new(faces),
        }
    }

    fn pieces(&self) -> Pieces {
        Pieces::new(
            Arc::clone(&self.ship),
            Arc::clone(&self.schedule),
            self.faces.clone(),
            self.rules.brace_holds_to,
            true,
            Arc::new(sinking::sea()),
            Some(Arc::clone(&self.shapes)),
        )
    }
}

/// The heights under a grid of points over a ship's Surfaces' piece, as a body would ask.
fn heights(surfaces: &Surfaces, layout: &ShipLayout) -> Vec<f64> {
    let bounds = SpatialIndex::bounds_of(layout);
    let mut found = Vec::new();
    for i in 0..12 {
        for j in 0..6 {
            let share = Vec2::new((i as f64 + 0.5) / 12.0, (j as f64 + 0.5) / 6.0).held();
            let at = (bounds.position
                + Vec2::new(bounds.size.x * share.x, bounds.size.y * share.y).held())
            .held();
            for y in [-6.0, -2.0, 0.0, 2.0, 6.0] {
                let point = Vec3::new(at.x, y, at.y);
                let surface = surfaces.under(point, 0.5, Surfaces::NONE);
                found.push(surface as f64);
                if surface != Surfaces::NONE {
                    found.push(surfaces.height_at(surface, point));
                }
            }
        }
    }

    found
}

fn walk_key(piece: i32) -> String {
    ShapeStock::key_up("walk", piece, DECK_UP, &[])
}

#[test]
fn a_second_reader_of_a_piece_shares_the_firsts_shape_and_stands_apart() {
    let found = Match::new();
    assert!(found.schedule.piece_count() > 1, "the fixture breaks");
    let first = found.pieces().faces(1);
    let second = found.pieces().faces(1);
    let layout = first.borrow_mut().layout(DECK_UP);
    assert!(
        Arc::ptr_eq(&layout, &second.borrow_mut().layout(DECK_UP)),
        "one cut layout"
    );
    let a = first.borrow_mut().surfaces(DECK_UP, None);
    let b = second.borrow_mut().surfaces(DECK_UP, None);
    assert!(
        !Shared::ptr_eq(&a, &b),
        "each reader stands on its own Surfaces"
    );
    let fresh = deck::surfaces(&layout);
    assert_eq!(
        heights(&b.borrow(), &layout),
        heights(&fresh, &layout),
        "answers as one built afresh"
    );
    // The C# then writes into one's private Gone and Tops by reflection and reads the other's:
    // here each Surfaces owns its `gone` and `tops` (Surfaces::shared_like), as the types say.
}

#[test]
fn a_frame_she_turns_onto_is_built_once_for_every_reader() {
    let found = Match::new();
    let first = found.pieces().faces(1);
    let second = found.pieces().faces(1);
    let up = Up::Starboard as i32;
    let a = first.borrow_mut().surfaces(up, None);
    let b = second.borrow_mut().surfaces(up, None);
    let layout = first.borrow_mut().layout(up);
    assert!(
        Arc::ptr_eq(&layout, &second.borrow_mut().layout(up)),
        "one framed layout"
    );
    assert!(!Shared::ptr_eq(&a, &b));
    let fresh = deck::surfaces(&layout);
    assert_eq!(heights(&b.borrow(), &layout), heights(&fresh, &layout));
    let open = first.borrow().shut_of(None);
    assert!(found.shapes.has(&ShapeStock::key_up("frame", 1, up, &open)));
}

#[test]
fn a_sliding_door_keeps_no_frame() {
    let found = Match::new();
    let faces = found.pieces().faces(1);
    let mut shut = faces.borrow().shut_of(None);
    if shut.is_empty() {
        // No watertight door on the fixture.
        return;
    }

    shut[0] = 0.5;
    let port = Up::Port as i32;
    faces.borrow().stock_frame(port, &shut);
    assert!(!found
        .shapes
        .has(&ShapeStock::key_up("frame", 1, port, &shut)));
}

#[test]
fn placed_at_places_her_and_her_pieces_as_pose_at_does() {
    let schedule = Match::new().schedule;
    let parted = sinking::after_parting(&schedule, 0.0);
    for tick in [
        0,
        schedule.hit_tick(),
        parted - 1,
        parted,
        parted + 300,
        schedule.end_tick(),
    ] {
        let placed = schedule.placed_at(tick).expect("a pose placed");
        let pose = schedule.pose_at(tick);
        assert_eq!(placed.standing, pose.standing, "tick {tick}");
        assert_eq!(placed.doors_shut, pose.doors_shut, "tick {tick}");
        assert_eq!(placed.opened, pose.opened, "tick {tick}");
        for &piece in &pose.standing {
            assert_eq!(
                placed.of_piece(piece).transform,
                pose.of_piece(piece).transform,
                "tick {tick}"
            );
        }
    }
}

/// Bots in every seat of a match, as the game fills one.
fn runner(sim: MatchSim) -> MatchRunner {
    let config = Arc::clone(&sim.config);
    let profile = BotProfile::for_tier(&config.data_root, &config.bot_tier)
        .expect("the bots' profile")
        .expect("a profile of her tier");
    let sources = BotInputSource::fill(&config, &Arc::new(profile), 0);
    MatchRunner::new(sim, sources)
}

/// A match whose shapes a ShapeWarmer built ahead is the match played without: digest for
/// digest past her parting, with her pieces' shapes and the bots' floors waiting in the stock
/// before she parts.
#[test]
fn a_warmed_match_plays_as_a_cold_one() {
    let made = |warm: bool| {
        let config = Arc::new(sinking::breaking(4, None));
        let sim = MatchSim::create(&config);
        if warm {
            assert!(ShapeWarmer::warm(&sim, None) > 0, "shapes built ahead");
            assert!(
                config.shapes().has(&walk_key(1)),
                "the bots' floors of her second piece, waiting"
            );
            // The graph every other bot copies, built too: none waits on it as she parts.
            let like = ShapeStock::key_up("walk-like", 1, DECK_UP, &[]);
            assert!(config.shapes().has(&like), "{like}");
        }

        runner(sim)
    };
    let mut cold = made(false);
    let mut warmed = made(true);
    let until = sinking::after_parting(&cold.sim.schedule, 5.0);
    while cold.tick() < until && !cold.sim.is_over() {
        cold.step();
        warmed.step();
        assert_eq!(
            warmed.digest.hex(),
            cold.digest.hex(),
            "tick {}",
            cold.tick()
        );
    }

    assert!(cold.tick() >= until, "played past her parting");
}

/// A match warmed in two parts (ShapeWarmer::ahead, then its Rest) on other threads, taken in
/// mid-match or once she has parted, plays as a cold one, digest for digest past her parting.
// Threads are this test's point; the sim itself never spawns one.
#[expect(
    clippy::disallowed_methods,
    reason = "threads are this test's point; the sim itself never spawns one"
)]
#[test]
fn a_match_warmed_in_two_parts_plays_as_a_cold_one_and_a_whole_one() {
    let breaking = || MatchSim::create(&Arc::new(sinking::breaking(4, None)));
    let mut cold = runner(breaking());
    let whole_sim = breaking();
    ShapeWarmer::warm(&whole_sim, None);
    let mut whole = runner(whole_sim);
    let parted = sinking::after_parting(&cold.sim.schedule, 0.0);
    let until = sinking::after_parting(&cold.sim.schedule, 5.0);
    let late_at = sinking::after_parting(&cold.sim.schedule, 2.0);

    let (early_sim, early) = std::thread::spawn(move || {
        let made = breaking();
        let rest = ShapeWarmer::ahead(&made, false, parted / 2);
        (made, rest)
    })
    .join()
    .expect("made ahead");
    let early = Arc::new(early.expect("a physical sinking"));
    let mut early_runner = runner(early_sim);
    let warming = {
        let early = Arc::clone(&early);
        std::thread::spawn(move || early.warm(None))
    };
    let mut warming = Some(warming);
    let mut early = Some(early);

    let late_sim = breaking();
    let mut late = ShapeWarmer::ahead(&late_sim, false, 1);
    let mut late_runner = runner(late_sim);
    assert!(
        late.as_ref().expect("a physical sinking").warm(None) > 0,
        "her parting's shapes left to the rest"
    );

    while cold.tick() < until && !cold.sim.is_over() {
        let due = early.as_ref().is_some_and(|rest| {
            warming
                .as_ref()
                .is_some_and(|warming| warming.is_finished())
                || early_runner.tick() >= rest.by()
        });
        if due {
            let built = warming.take().unwrap().join().expect("warmed");
            assert!(built > 0, "her parting's shapes left to the rest");
            assert!(early.take().unwrap().take_in() > 0);
            assert!(early_runner.tick() < parted, "taken in before she parts");
        }

        if late.is_some() && late_runner.tick() >= late_at {
            late.take().unwrap().take_in();
        }

        cold.step();
        whole.step();
        early_runner.step();
        late_runner.step();
        let tick = cold.tick();
        assert_eq!(
            whole.digest.hex(),
            cold.digest.hex(),
            "warmed whole, tick {tick}"
        );
        assert_eq!(
            early_runner.digest.hex(),
            cold.digest.hex(),
            "rest taken in early, tick {tick}"
        );
        assert_eq!(
            late_runner.digest.hex(),
            cold.digest.hex(),
            "rest taken in late, tick {tick}"
        );
    }

    assert!(cold.tick() >= until, "played past her parting");
    assert!(early.is_none(), "the early rest taken in");
    assert!(late.is_none(), "the late rest taken in");
}

/// Every Faces of a piece from one stock (each bot has its own) reads her cells in a frame
/// through one map, framed once (ADR 0084).
#[test]
fn every_faces_of_a_piece_reads_her_cells_in_a_frame_through_one_map() {
    let found = Match::new();
    let pose = found
        .schedule
        .pose_at(sinking::after_parting(&found.schedule, 1.0));
    let own = pose.of_piece(1);
    assert!(own.cells.is_some(), "the fixture floods cell by cell");
    let up = Up::Starboard as i32;
    let first = found.pieces().faces(1).borrow_mut().framed(&own, up);
    let second = found.pieces().faces(1).borrow_mut().framed(&own, up);
    assert!(
        Arc::ptr_eq(
            first.cells.as_ref().expect("her cells framed"),
            second.cells.as_ref().expect("her cells framed")
        ),
        "one map of her cells in the frame"
    );
}

/// The piece and frame a stock's key names (ShapeStock::key_up), under a name.
fn frame_of(key: &str, name: &str) -> Option<(i32, i32)> {
    let mut parts = key.strip_prefix(name)?.split('/');
    let piece = parts.next()?.parse().ok()?;
    let up = parts.next()?.parse().ok()?;
    Some((piece, up))
}

/// A frame built ahead has her cells under its floors' corners found (WalkGraph::read_ahead):
/// no bot finds them on the tick it first reads the water there (ADR 0084).
#[test]
fn a_warmed_frame_has_her_cells_under_its_floors_found() {
    let config = Arc::new(sinking::breaking(4, None));
    ShapeWarmer::warm(&MatchSim::create(&config), None);
    let shapes = config.shapes();
    let mut frames = 0;
    for key in shapes.keys() {
        let Some((piece, up)) = frame_of(&key, "walk-like/") else {
            continue;
        };
        if up == DECK_UP {
            continue;
        }

        let cells = shapes.take(
            &ShapeStock::key_up("cells", piece, up, &[]),
            || -> CellMap { panic!("no cells framed for {key}") },
        );
        let like = shapes.take(&key, || -> OnceLock<Arc<WalkGraph>> {
            panic!("no graph under {key}")
        });
        assert!(like.get().expect("built ahead").read_in(&cells), "{key}");
        frames += 1;
    }

    assert!(frames > 0, "a frame she turns onto");
}

/// The frames a match's pieces stand turned onto with their doors at rest, tick by tick of her
/// sinking, that a ShapeWarmer left unbuilt, and how many ticks she stood turned on one.
fn frames_left_unbuilt(config: MatchConfig) -> (Vec<String>, i32) {
    let config = Arc::new(config);
    let sim = MatchSim::create(&config);
    ShapeWarmer::warm(&sim, None);
    let shapes = config.shapes();
    let schedule = config.schedule();
    let keep = config.rules.brace_holds_to;
    let mut ups = vec![DECK_UP; schedule.piece_count() as usize];
    let mut stood = vec![false; schedule.piece_count() as usize];
    stood[0] = true;
    let mut left: Vec<String> = Vec::new();
    let mut turned = 0;
    for tick in 0..schedule.end_tick() {
        let pose = schedule.placed_at(tick).expect("a pose placed");
        for &piece in &pose.standing {
            let at = piece as usize;
            if !stood[at] {
                stood[at] = true;
                let mut parent = schedule.parent_of(piece);
                while !stood[parent as usize] {
                    parent = schedule.parent_of(parent);
                }

                ups[at] = ups[parent as usize];
            }

            let own = pose.of_piece(piece);
            ups[at] = Faces::up_after(&own, ups[at], keep);
            if ups[at] == DECK_UP {
                continue;
            }

            let faces = sim.pieces.borrow_mut().faces(piece);
            let shut = faces.borrow().shut_of(Some(&own));
            if Faces::at_rest(&shut) {
                turned += 1;
                let key = ShapeStock::key_up("frame", piece, ups[at], &shut);
                if !shapes.has(&key) && !left.contains(&key) {
                    left.push(key);
                }
            }
        }
    }

    (left, turned)
}

/// Every frame a piece of hers stands turned onto with its doors at rest, on any tick of her
/// sinking, is built ahead: one held for less than the warmer's stride too (ADR 0084). The
/// reference's small liner (ADR 0122) at seed 1 holds two for a few ticks (doors failing).
#[test]
fn a_warm_builds_every_frame_she_turns_onto_however_briefly() {
    let liner = crate::common::on_reference(|| {
        let rules = Arc::new(sinking::match_rules("default"));
        MatchConfig::from_rules(&rules, 1, 4, "small_titanic", Some(&sinking::fleet()))
    });
    for (name, config) in [("weak hull", sinking::breaking(4, None)), ("liner", liner)] {
        let (left, turned) = frames_left_unbuilt(config);
        assert!(turned > 0, "{name}: a frame she turns onto");
        assert!(left.is_empty(), "{name}: {left:?}");
    }
}

/// A match let go of lets go of her shapes: a kit built ahead that no bot claimed holds faces
/// that hold her stock, and would keep it and all it holds for good (ShapeStock::let_go).
#[test]
fn a_match_let_go_of_lets_go_of_her_shapes() {
    let config = Arc::new(sinking::breaking(4, None));
    let sim = MatchSim::create(&config);
    ShapeWarmer::warm(&sim, None);
    assert!(config.shapes().has(&walk_key(1)), "a kit no bot claimed");
    let shapes = Arc::downgrade(&config.shapes());
    drop(sim);
    drop(config);
    assert!(shapes.upgrade().is_none(), "her stock, kept");
}

/// The kinds of shape kept under a key: its own, or each of an offered kit's.
fn kind_of(stock: &ShapeStock, key: &str) -> String {
    let kept = stock
        .kept(key)
        .unwrap_or_else(|| panic!("nothing kept under {key}"));
    let kept: &(dyn Any + Send + Sync) = &*kept;
    if kept.is::<WalkKit>() {
        "Faces, WalkGraph".to_string()
    } else if kept.is::<FrameKit>() {
        "ShipLayout, Surfaces, WalkGraph".to_string()
    } else if kept.is::<Shared<WalkGraph>>() {
        "WalkGraph".to_string()
    } else if kept.is::<Shared<Surfaces>>() || kept.is::<Surfaces>() {
        "Surfaces".to_string()
    } else {
        format!("{:?}", kept.type_id())
    }
}

#[test]
fn a_warm_in_two_parts_leaves_the_stock_as_a_whole_warm_does() {
    let whole_config = Arc::new(sinking::breaking(4, None));
    ShapeWarmer::warm(&MatchSim::create(&whole_config), None);
    let keys = whole_config.shapes().keys();
    assert!(
        keys.iter().any(|key| key.starts_with("frame/")),
        "a frame she turns onto"
    );
    assert!(
        keys.iter().any(|key| key.starts_with("walk/1/")),
        "the bots' floors of her second piece"
    );
    let parted = sinking::after_parting(&whole_config.schedule(), 0.0);
    for ticks in [1, parted / 2, parted + 1, i32::MAX] {
        let config = Arc::new(sinking::breaking(4, None));
        let rest: Rest = ShapeWarmer::ahead(&MatchSim::create(&config), false, ticks)
            .expect("a physical sinking");
        let ahead = config.shapes().keys();
        let built = rest.warm(None);
        assert_eq!(
            config.shapes().keys(),
            ahead,
            "the rest builds into a stock of its own, first part to tick {ticks}"
        );
        rest.take_in();
        assert_eq!(config.shapes().keys(), keys, "first part to tick {ticks}");
        for key in &keys {
            assert_eq!(
                kind_of(&config.shapes(), key),
                kind_of(&whole_config.shapes(), key),
                "{key}"
            );
        }

        if ticks < parted {
            assert!(
                built > 0,
                "her parting's shapes left to the rest, first part to tick {ticks}"
            );
            assert!(!ahead.contains(&walk_key(1)), "first part to tick {ticks}");

            // The bots' faces of her second piece, built aside: taken in, what they build is
            // kept in her stock, as a whole warm's are.
            let kit = config
                .shapes()
                .take(&walk_key(1), || -> WalkKit { panic!("no floors") });
            let faces = kit.faces.borrow();
            let open = faces.shut_of(None);
            let mut up = DECK_UP + 1;
            while up < Faces::UP_COUNT
                && config
                    .shapes()
                    .has(&ShapeStock::key_up("frame", 1, up, &open))
            {
                up += 1;
            }

            assert!(up < Faces::UP_COUNT, "a frame of hers left unbuilt");
            faces.stock_frame(up, &open);
            assert!(
                config
                    .shapes()
                    .has(&ShapeStock::key_up("frame", 1, up, &open)),
                "kept in her stock"
            );
        }
    }
}

#[test]
fn a_match_jumped_past_her_parting_is_warmed_for_it_ahead() {
    let config = Arc::new(sinking::breaking(4, None));
    let jumped = sinking::after_parting(&config.schedule(), 2.0);
    let sim = MatchSim::from_snapshot(&MatchJump::snapshot(&config, jumped), &config);
    let rest =
        ShapeWarmer::ahead(&sim, false, ShapeWarmer::AHEAD_TICKS).expect("a physical sinking");
    assert!(
        config.shapes().has(&walk_key(1)),
        "her pieces' floors, ahead"
    );
    assert!(rest.by() > jumped + ShapeWarmer::AHEAD_TICKS - (3 * ShapeWarmer::STRIDE));
}

/// A shape of its own, told apart by pointer.
fn thing() -> Stocked {
    Arc::new(0_u8)
}

#[test]
fn a_stock_takes_in_what_a_stock_set_aside_built_and_nothing_else() {
    let stock = Arc::new(ShapeStock::new());
    let held = thing();
    let claimed = thing();
    let built = thing();
    let readers = thing();
    stock.offer("held", Arc::clone(&held));
    stock.offer("claimed", Arc::clone(&claimed));
    let aside = stock.aside();
    assert_eq!(
        aside.keys(),
        vec!["claimed", "held"],
        "set aside holding what it held"
    );
    assert!(Arc::ptr_eq(&stock.claim("claimed").unwrap(), &claimed));
    aside.offer("built", Arc::clone(&built));
    stock.offer("both", Arc::clone(&readers));
    aside.offer("both", thing());
    assert_eq!(
        stock.keys(),
        vec!["both", "held"],
        "nothing built aside is kept until taken in"
    );
    assert_eq!(stock.take_in(&aside), 1);
    assert_eq!(stock.keys(), vec!["both", "built", "held"]);
    assert!(Arc::ptr_eq(&stock.kept("built").unwrap(), &built));
    assert!(
        Arc::ptr_eq(&stock.kept("both").unwrap(), &readers),
        "a reader's first stays"
    );
    assert!(!stock.has("claimed"), "claimed, never kept again");
    assert!(
        Arc::ptr_eq(&aside.kept("both").unwrap(), &readers),
        "taken in, it asks the stock that took it in"
    );
    let later = thing();
    aside.offer("later", Arc::clone(&later));
    assert!(Arc::ptr_eq(&stock.claim("later").unwrap(), &later));
    assert!(!aside.has("later"));
    assert_eq!(stock.take_in(&aside), 0, "taken in once");
}

#[test]
fn a_warmer_stops_when_asked() {
    let sim = MatchSim::create(&Arc::new(sinking::breaking(1, None)));
    assert_eq!(ShapeWarmer::warm(&sim, Some(&|| true)), 0);
}

#[test]
fn a_warmer_keeps_her_data_hash() {
    let bonus_rules = Arc::new(matches::bonus_rules_of(1.0, 45.0, 0.0, None));
    let config = sinking::breaking(4, Some(bonus_rules));
    let hash = config.data_hash();
    let config = Arc::new(config);
    ShapeWarmer::warm(&MatchSim::create(&config), None);
    assert_eq!(config.kept_data_hash(), hash, "kept as warmed");

    // C# then changes the very BonusRules the config holds, which the kept hash does not see.
    // Here the config's data are Arcs nobody changes: new rules are a new Arc, which the kept
    // hash does not hold (MatchConfig.Holds), so it is walked again.
    let mut changed = Arc::try_unwrap(config)
        .ok()
        .expect("the config held by the test alone");
    let mut rules = (**changed.bonus_rules.as_ref().unwrap()).clone();
    rules.interval += 1.0;
    changed.bonus_rules = Some(Arc::new(rules));
    assert_ne!(changed.data_hash(), hash, "walked again");
    assert_eq!(
        changed.kept_data_hash(),
        changed.data_hash(),
        "kept only for her data"
    );
}

#[test]
fn bots_take_the_floors_a_warmer_built_ahead() {
    let config = Arc::new(sinking::breaking(1, None));
    let sim = MatchSim::create(&config);
    let mut pieces = Pieces::new(
        Arc::clone(&config.ship),
        Arc::clone(&sim.schedule),
        sim.faces.clone(),
        config.rules.brace_holds_to,
        true,
        Arc::new(sinking::sea()),
        Some(config.shapes()),
    );
    let built = pieces.faces(1);
    let (layout, surfaces) = {
        let mut faces = built.borrow_mut();
        (faces.layout(DECK_UP), faces.surfaces(DECK_UP, None))
    };
    let graph = Shared::new(WalkGraph::new(
        layout,
        surfaces.clone(),
        Arc::clone(&config.rules),
    ));
    let key = walk_key(1);
    config.shapes().offer(
        &key,
        Arc::new(WalkKit {
            faces: built,
            graph: graph.clone(),
        }),
    );
    let floors = BotInputSource::floors_of(&config);
    assert!(Shared::ptr_eq(&floors.borrow_mut().surfaces(1), &surfaces));
    assert!(Shared::ptr_eq(
        &floors.borrow_mut().graph(Faces::UP_COUNT, None),
        &graph
    ));
    assert!(!config.shapes().has(&key), "claimed by one reader");
}

#[test]
fn bots_take_her_decks_floors_a_warmer_built_ahead() {
    let cold = BotInputSource::floors_of(&Arc::new(sinking::breaking(4, None)))
        .borrow_mut()
        .graph(DECK_UP, None);
    let config: Arc<MatchConfig> = Arc::new(sinking::breaking(4, None));
    ShapeWarmer::warm(&MatchSim::create(&config), None);
    let key = walk_key(0);
    assert!(config.shapes().has(&key), "her decks' walk graph, waiting");
    let waiting = config
        .shapes()
        .take(&key, || -> Shared<WalkGraph> { panic!("none waiting") });
    let first = BotInputSource::floors_of(&config)
        .borrow_mut()
        .graph(DECK_UP, None);
    assert!(Shared::ptr_eq(&first, &waiting));
    assert!(!config.shapes().has(&key), "claimed by one reader");
    let next = BotInputSource::floors_of(&config)
        .borrow_mut()
        .graph(DECK_UP, None);
    assert!(!Shared::ptr_eq(&next, &waiting), "the next builds its own");
    let waiting = waiting.borrow();
    let cold = cold.borrow();
    assert_eq!(waiting.zone_count(), cold.zone_count(), "zones");
    for platform in 0..config.ship.platforms.len() as i32 {
        assert_eq!(
            waiting.deck_of(platform),
            cold.deck_of(platform),
            "platform {platform}"
        );
    }

    assert!(!waiting.portals().is_empty());
    assert_eq!(
        format!("{:?}", waiting.portals()),
        format!("{:?}", cold.portals()),
        "portals"
    );
}
