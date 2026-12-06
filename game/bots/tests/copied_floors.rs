//! Bots whose floors are copied from her decks' walk graph built once (ADR 0008) play the
//! match bots that each built their own play, to the same digest.

use shoal_jobs::JobPool;
use sim::ai::bot_floors::BotFloors;
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::ai::walk_graph::WalkGraph;
use sim::faces::Up;
use sim::input_source::InputSource;
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::shape_stock::ShapeStock;
use sim::shared::Shared;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3;
use std::sync::Arc;

/// A runner of a config's match whose bots each build her decks' walk graph of their own, as
/// every bot did before ADR 0008: nothing kept for them in the stock but her decks' Surfaces.
fn built_own(config: &Arc<MatchConfig>, pool: Option<&Arc<JobPool>>) -> MatchRunner {
    let profile = Arc::new(
        BotProfile::for_tier(&config.data_root, &config.bot_tier)
            .expect("the bot profiles")
            .expect("the match's bot tier"),
    );
    let sources = (0..config.seats)
        .map(|seat| {
            let deck = ShapeStock::deck_of(&config.shapes(), &config.ship, &config.grid());
            let surfaces = Surfaces::new(Arc::clone(&config.ship), None, Some(&deck));
            let graph = WalkGraph::new(
                Arc::clone(&config.ship),
                Shared::new(surfaces),
                Arc::clone(&config.rules),
            );
            let floors = BotFloors::new(Shared::new(graph), Arc::clone(config));
            Box::new(BotInputSource::new(
                seat,
                Arc::clone(&profile),
                Arc::clone(config),
                Some(Shared::new(floors)),
            )) as Box<dyn InputSource>
        })
        .collect();
    assert!(
        !config.shapes().has(&BotInputSource::decks_walk_like()),
        "no graph built for them all"
    );
    let mut runner = MatchRunner::new(MatchSim::create(config), sources);
    if let Some(pool) = pool {
        runner.set_spread(Arc::new(bots::JobSpread(Arc::clone(pool))));
    }
    runner
}

/// A runner's match played for so many ticks or to its end: the tick it stopped at, and its digest.
fn played(mut runner: MatchRunner, ticks: i32) -> String {
    runner.run(ticks);
    format!(
        "{} {} {}",
        runner.tick(),
        runner.is_over(),
        runner.digest.hex()
    )
}

#[test]
fn a_copy_is_the_graph_built_over_its_surfaces() {
    let ships = [
        "barque",
        "ferry",
        "freighter",
        "small_titanic",
        "steamer",
        "titanic",
        "trawler",
        "tug",
    ];
    for ship in ships {
        let config = bots::config(ship, 1701, 0);
        let like = BotInputSource::decks_like(&config);
        let copy = BotInputSource::decks_graph(&config);
        let copy = copy.borrow();
        assert!(
            !Shared::ptr_eq(&copy.surfaces(), &like.surfaces()),
            "{ship}: her own Surfaces"
        );
        let deck = ShapeStock::deck_of(&config.shapes(), &config.ship, &config.grid());
        let surfaces = Shared::new(Surfaces::new(Arc::clone(&config.ship), None, Some(&deck)));
        let fresh = WalkGraph::new(
            Arc::clone(&config.ship),
            surfaces.clone(),
            Arc::clone(&config.rules),
        );
        assert_eq!(copy.zone_count(), fresh.zone_count(), "{ship}");
        assert_eq!(
            format!("{:?}", copy.portals()),
            format!("{:?}", fresh.portals()),
            "{ship}"
        );
        for platform in 0..config.ship.platforms.len() as i32 {
            assert_eq!(copy.deck_of(platform), fresh.deck_of(platform), "{ship}");
        }
        for zone in 0..fresh.zone_count() {
            assert_eq!(
                copy.room_of(zone),
                fresh.room_of(zone),
                "{ship} zone {zone}"
            );
        }

        // Every point of her floors, every half metre, in the same zone: her rooms' pieces
        // and her doors' depths read alike.
        let step = config.rules.step_height;
        let surfaces = surfaces.borrow();
        for platform in &config.ship.platforms {
            let area = platform.area;
            let mut x = area.position.x + 0.25;
            while x < area.end().x {
                let mut z = area.position.y + 0.25;
                while z < area.end().y {
                    let point = Vec3::new(x, platform.height, z);
                    let surface = surfaces.under(point, step, Surfaces::NONE);
                    assert_eq!(
                        copy.zone_at(point, surface),
                        fresh.zone_at(point, surface),
                        "{ship} at {point:?}"
                    );
                    z += 0.5;
                }
                x += 0.5;
            }
        }

        let floors = BotInputSource::floors_of(&config);
        let graph = floors.borrow_mut().graph(Up::Deck as i32, None);
        assert!(
            !Shared::ptr_eq(&graph.borrow().surfaces(), &like.surfaces()),
            "{ship}: each bot's floors their own"
        );
    }
}

#[test]
fn bots_on_copied_floors_play_the_match_bots_on_their_own_play() {
    let ticks = 1_000_000;
    let own = played(built_own(&bots::config("steamer", 1701, 8), None), ticks);
    assert!(own.contains(" true "), "a whole match: {own}");
    let config = bots::config("steamer", 1701, 8);
    let in_turn = played(bots::bots_only(&config, None), ticks);
    assert!(config.shapes().has(&BotInputSource::decks_walk_like()));
    assert_eq!(in_turn, own, "copied in turn");
    let pool = Arc::new(JobPool::new(4));
    let config = bots::config("steamer", 1701, 8);
    let side_by_side = played(bots::bots_only(&config, Some(&pool)), ticks);
    assert_eq!(side_by_side, own, "copied side by side");
}

#[test]
fn bots_on_copied_floors_play_her_liner_as_bots_on_their_own() {
    let ticks = 60 * 30;
    let pool = Arc::new(JobPool::new(8));
    let own = played(
        built_own(&bots::config("titanic", 1701, 8), Some(&pool)),
        ticks,
    );
    let copied = played(
        bots::bots_only(&bots::config("titanic", 1701, 8), Some(&pool)),
        ticks,
    );
    assert_eq!(copied, own);
}
