//! WalkGraphDecksTests, the sim's own: a walk graph's open decks (WalkGraph.LinkDecks) are the
//! ones its sweep along x made trying every platform against each that starts no further along
//! x past its end — whatever heights they stand at — though it tries only those at a height
//! equal to the platform's own (#312). Seeded layouts of platforms on a grid, at heights a hair
//! apart either side of IsEqualApprox's tolerance, which counts by the first of the two.

mod common;

use std::sync::Arc;

use common::deck;
use indexmap::IndexMap;
use sim::ai::WalkGraph;
use sim::{Rect2, SeedStreams, Shared, ShipLayout, ShipPlatform, SimMath, SimRng, Vec2, Vec3};

/// Heights at and either side of the tolerance about 3 and about 6 (1e-5 of each), and a zero of each sign.
const HEIGHTS: [f64; 14] = [
    0.0,
    -0.0,
    3.0,
    3.0 + 1e-6,
    3.0 - 2.99e-5,
    3.0 + 2.99e-5,
    3.0 + 3.00001e-5,
    3.0 + 3.1e-5,
    3.0 + 5.99e-5,
    6.0,
    6.0 - 5.99e-5,
    6.0 + 6.00001e-5,
    6.0 + 1.2e-4,
    9.5,
];

#[test]
fn the_open_decks_are_those_of_every_pair_the_sweep_tries() {
    let rules = Arc::new(deck::rules());
    let mut rng = SeedStreams::derive(312, "decks");
    for made in 0..24 {
        let layout = Arc::new(scattered(&mut rng, 160));
        let surfaces = Shared::new(deck::surfaces(&layout));
        let graph = WalkGraph::new(Arc::clone(&layout), surfaces, Arc::clone(&rules));
        let decks = swept(&layout.platforms);
        for (platform, &swept) in decks.iter().enumerate() {
            assert_eq!(
                graph.deck_of(platform as i32) - graph.deck_of(0),
                swept,
                "layout {made}, platform {platform}"
            );
        }
    }
}

/// So many platforms on a half-metre grid, a few metres across, each at one of Heights: many
/// meeting along an edge, many standing on one another's.
fn scattered(rng: &mut SimRng, count: usize) -> ShipLayout {
    let mut layout = ShipLayout {
        freeboard: 3.0,
        ..ShipLayout::default()
    };
    for _ in 0..count {
        let area = Rect2::from_xywh(
            rng.randi_range(0, 30) as f64 * 0.5,
            rng.randi_range(0, 12) as f64 * 0.5,
            rng.randi_range(1, 6) as f64 * 0.5,
            rng.randi_range(1, 4) as f64 * 0.5,
        );
        let height = HEIGHTS[rng.randi_range(0, HEIGHTS.len() as i32 - 1) as usize];
        layout.platforms.push(ShipPlatform {
            area,
            height,
            ..ShipPlatform::default()
        });
    }

    layout.spawns = vec![Vec3::ZERO];
    layout
}

/// Per platform its open deck, numbered from 0 in the order of their first platform: every
/// platform tried, in the order they start along x, against each that starts no further along
/// x past its end, as WalkGraph swept them before it kept to their heights.
fn swept(platforms: &[ShipPlatform]) -> Vec<i32> {
    let mut parent: Vec<usize> = (0..platforms.len()).collect();
    let mut starts: Vec<Vec2> = platforms
        .iter()
        .enumerate()
        .map(|(index, platform)| Vec2::new(platform.area.position.x, index as f64))
        .collect();
    starts.sort_by(|a, b| Vec2::compare(*a, *b));
    for at in 0..starts.len() {
        let first = &platforms[starts[at].y as usize];
        let reach = first.area.end().x + WalkGraph::EDGE + WalkGraph::SWEEP_SLACK;
        let mut next = at + 1;
        while next < starts.len() && starts[next].x <= reach {
            if touch(first, &platforms[starts[next].y as usize]) {
                let a = root(&parent, starts[at].y as usize);
                let b = root(&parent, starts[next].y as usize);
                parent[a.max(b)] = a.min(b);
            }

            next += 1;
        }
    }

    let mut deck_of_root: IndexMap<usize, i32> = IndexMap::new();
    (0..platforms.len())
        .map(|index| {
            let root = root(&parent, index);
            let next = deck_of_root.len() as i32;
            *deck_of_root.entry(root).or_insert(next)
        })
        .collect()
}

/// WalkGraph's own: at one height, the first's tolerance, and meeting along an edge.
fn touch(a: &ShipPlatform, b: &ShipPlatform) -> bool {
    if !SimMath::is_equal_approx(a.height, b.height) {
        return false;
    }

    let overlap_x = SimMath::min(a.area.end().x, b.area.end().x)
        - SimMath::max(a.area.position.x, b.area.position.x);
    let overlap_z = SimMath::min(a.area.end().y, b.area.end().y)
        - SimMath::max(a.area.position.y, b.area.position.y);
    overlap_x >= -WalkGraph::EDGE
        && overlap_z >= -WalkGraph::EDGE
        && SimMath::max(overlap_x, overlap_z) > WalkGraph::EDGE
}

fn root(parent: &[usize], index: usize) -> usize {
    let mut index = index;
    while parent[index] != index {
        index = parent[index];
    }

    index
}
