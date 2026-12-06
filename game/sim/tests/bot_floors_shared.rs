//! Every bot has floors of its own (ADR 0005), and the walk graph of a piece of her, or of a
//! frame she turns onto with her watertight doors at rest, is the same for all of them: it is
//! built once a match and copied for each (ADR 0010, ADR 0018), never built again by every bot
//! on the tick they all see her part. Found by the soak (`cargo run --release -p bots --example
//! soak`): on a Titanic of 64 bots, the tick they saw her part took 7 s in turn, every bot
//! building her pieces' graphs.

mod common;

use std::sync::{Arc, OnceLock};

use common::sinking;
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::walk_graph::WalkGraph;
use sim::faces::Up;
use sim::{Faces, MatchSim, Pieces, ShapeStock, Shared};

const DECK_UP: i32 = Up::Deck as i32;

/// A graph's zones and portals, as text: what two graphs built alike agree on.
fn shape(graph: &WalkGraph) -> String {
    format!(
        "{} zones; portals {:?}",
        graph.zone_count(),
        graph.portals()
    )
}

#[test]
fn every_bots_graph_of_a_piece_is_a_copy_of_one_built_once() {
    let config = Arc::new(sinking::breaking(2, None));
    assert!(config.schedule().piece_count() > 1, "the fixture breaks");
    let at = Faces::UP_COUNT; // her second piece's decks
    let first = BotInputSource::floors_of(&config);
    let second = BotInputSource::floors_of(&config);
    let a = first.borrow_mut().graph(at, None);
    let key = ShapeStock::key_up("walk-like", 1, DECK_UP, &[]);
    assert!(config.shapes().has(&key), "built once for every bot");
    let like = config.shapes().take(&key, || -> OnceLock<Arc<WalkGraph>> {
        panic!("none built")
    });
    let like = Arc::clone(like.get().expect("built by the first bot"));
    let b = second.borrow_mut().graph(at, None);
    assert!(!Shared::ptr_eq(&a, &b), "each bot walks a graph of its own");
    assert!(
        !Shared::ptr_eq(&a.borrow().surfaces(), &b.borrow().surfaces()),
        "over a Surfaces of its own"
    );
    assert!(Shared::ptr_eq(
        &a.borrow().surfaces(),
        &first.borrow_mut().surfaces(1)
    ));

    // What each bot built for itself before: a graph over its piece's own decks.
    let cold = Arc::new(sinking::breaking(2, None));
    let sim = MatchSim::create(&cold);
    let mut pieces = Pieces::new(
        Arc::clone(&cold.ship),
        Arc::clone(&sim.schedule),
        sim.faces.clone(),
        cold.rules.brace_holds_to,
        true,
        Arc::new(sinking::sea()),
        Some(cold.shapes()),
    );
    let faces = pieces.faces(1);
    let (layout, surfaces) = {
        let mut faces = faces.borrow_mut();
        (faces.layout(DECK_UP), faces.surfaces(DECK_UP, None))
    };
    let built = shape(&WalkGraph::new(layout, surfaces, Arc::clone(&cold.rules)));
    assert!(!like.portals().is_empty());
    assert_eq!(shape(&like), built, "the one built");
    assert_eq!(shape(&a.borrow()), built, "the first bot's");
    assert_eq!(shape(&b.borrow()), built, "the second bot's");
}

#[test]
fn every_bots_graph_of_a_frame_at_rest_is_a_copy_of_one_built_once() {
    let config = Arc::new(sinking::breaking(2, None));
    let up = Up::Starboard as i32;
    let first = BotInputSource::floors_of(&config);
    let second = BotInputSource::floors_of(&config);
    let a = first.borrow_mut().graph(up, None);
    let b = second.borrow_mut().graph(up, None);
    assert!(!Shared::ptr_eq(&a, &b));
    let doors = config
        .ship
        .structure
        .as_ref()
        .map_or(0, |s| s.openings.iter().filter(|o| o.shuts_at_hit).count());
    let key = ShapeStock::key_up("walk-like", 0, up, &vec![0.0; doors]);
    assert!(config.shapes().has(&key), "built once for every bot: {key}");
    assert!(a.borrow().zone_count() > 0);
    assert_eq!(shape(&a.borrow()), shape(&b.borrow()));
}
