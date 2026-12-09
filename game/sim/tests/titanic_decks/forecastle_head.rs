//! TitanicForecastleHeadTests (from the Godot tests/unit/core/test_titanic_forecastle_head.gd):
//! her forecastle head (#469) runs on to her stem along her side as Plate IV draws it, never
//! past her shell, and her shell there is the plate's side.

use std::sync::{Arc, OnceLock};

use crate::common::{deck, sinking};
use crate::text::hundredths;
use sim::sim_math::SimMath;
use sim::{ShipLayout, Surfaces, Vec2, Vec3};

/// Her forecastle head's deck (tools/gen_titanic.py's FCSL[1]).
const HEAD: f64 = 4.9375;

/// A body's step (data/rules/brawl.tres), how far off the deck its feet may stand.
const STEP: f64 = 0.35;

/// Plate IV's half breadths of her forecastle head at stations along her (x, half breadth), off
/// her side's line (tools/titanic_plates/forecastle.py's SIDE). Godot keeps each as 32-bit floats.
fn plate() -> [Vec2; 5] {
    [
        Vec2::new(113.91, 8.16).held(),
        Vec2::new(117.92, 6.77).held(),
        Vec2::new(121.93, 5.01).held(),
        Vec2::new(125.94, 3.00).held(),
        Vec2::new(129.28, 1.04).held(),
    ]
}

/// How far short of her stem the deck may stop: where she is a few tenths across.
const STEM_SHORT: f64 = 0.5;

/// How far in from her plate's side, or her shell where that stands inside it, the deck may stop.
const SIDE_SHORT: f64 = 0.35;

/// The grain the deck's edge is found to.
const GRAIN: f64 = 0.01;

struct Her {
    layout: Arc<ShipLayout>,
    surfaces: Surfaces,
}

fn her() -> &'static Her {
    static HER: OnceLock<Her> = OnceLock::new();
    HER.get_or_init(|| {
        let layout = Arc::new(
            sinking::fleet()
                .layout("titanic")
                .unwrap_or_else(|error| panic!("{error}"))
                .expect("the titanic"),
        );
        let surfaces = deck::surfaces(&layout);
        Her { layout, surfaces }
    })
}

/// Her stem's head, where her shell closes: her last section's forward end.
fn stem() -> f64 {
    let sections = &her().layout.structure.as_ref().unwrap().sections;
    let last = &sections[sections.len() - 1];
    last.x + (last.length * 0.5)
}

/// Whether a body's feet at x, z stand on her forecastle head's deck, or on gear standing a
/// step high on it, its footing that deck.
fn on_head(x: f64, z: f64) -> bool {
    let surfaces = &her().surfaces;
    let point = Vec3::new(x, HEAD, z).held();
    let surface = surfaces.under(point, STEP, Surfaces::NONE);
    if surface == Surfaces::NONE {
        return false;
    }

    let deck = surfaces.footing(surface);
    deck != Surfaces::NONE && SimMath::is_equal_approx(surfaces.height_at(deck, point), HEAD)
}

/// How far out from her centre line her forecastle head's deck runs at x on a way's side.
fn deck_half(x: f64, way: f64) -> f64 {
    let mut z = 0.0;
    while on_head(x, way * (z + GRAIN)) {
        z += GRAIN;
    }

    z
}

#[test]
fn her_forecastle_head_runs_on_to_her_stem() {
    let stem = stem();
    let mut x = 112.5;
    while x < stem && on_head(x + GRAIN, 0.0) {
        x += GRAIN;
    }

    assert!(
        x > stem - STEM_SHORT,
        "her forecastle head ends {} m short of her stem",
        hundredths(stem - x)
    );
}

#[test]
fn her_forecastle_head_follows_her_plate_s_side_inside_her_shell() {
    let structure = her().layout.structure.as_ref().unwrap();
    for station in plate() {
        for way in [-1.0, 1.0] {
            let shell = structure.half_breadth(station.x, HEAD - 0.001, way as i32);
            let side = SimMath::min(station.y, shell);
            let deck = deck_half(station.x, way);
            let at = format!(
                "at x {}, side {}: deck {}, plate {}, shell {}",
                hundredths(station.x),
                way as i32,
                hundredths(deck),
                hundredths(station.y),
                hundredths(shell)
            );
            assert!(deck <= side, "inside her plate's side and her shell {at}");
            assert!(
                deck > side - SIDE_SHORT,
                "out to her plate's side or her shell {at}"
            );
        }
    }
}

#[test]
fn her_forecastle_head_s_shell_is_her_plate_s_side() {
    let structure = her().layout.structure.as_ref().unwrap();
    let tolerance = structure.section_tolerance;
    for station in plate() {
        for way in [-1, 1] {
            let shell = structure.half_breadth(station.x, HEAD - 0.001, way);
            assert!(
                (shell - station.y).abs() <= tolerance,
                "her shell at x {}, side {way}, against her plate's side: {}",
                hundredths(station.x),
                hundredths(shell)
            );
        }
    }
}
