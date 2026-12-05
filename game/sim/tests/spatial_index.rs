//! The C# `SpatialIndexTests`, ported from the Godot tests/unit/core/test_spatial_index.gd,
//! test for test. The spatial index (SH18): a uniform grid in ship space behind Surfaces, the
//! bodies' contacts and the shoves' candidates, whose answers are a scan's in a scan's order —
//! it changes how fast the sim answers, never what (D4). The Godot suite changes the one shared
//! IndexRules for a match and puts it back; a config reads its own here (MatchConfig.Grid), so
//! the test's match's own is given.

mod common;

use std::sync::Arc;

use common::{deck, sims, snapshots, titanic_scale};
use sim::input_frame::InputFrame;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_platform::ShipPlatform;
use sim::ship_railing::ShipRailing;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sim_event::EventKind;
use sim::sim_rng::SimRng;
use sim::surfaces::Contact;
use sim::{
    IndexRules, MatchSim, PlaneShapes, Rect2, ShipLayout, ShipPose, SpatialIndex, Surfaces,
    Transform3D, Vec2, Vec3,
};

const LEVELS: [f64; 5] = [-5.6, -2.8, 0.0, 2.8, 5.6];

/// The grids the brute-force check builds, metres a cell: finer than the bodies, the data's,
/// and coarser than the steamer's rooms.
const SIDES: [f64; 3] = [0.5, 1.0, 2.5];

/// Their bands, metres high: finer than a step, about a deck, and one band.
const BANDS: [f64; 3] = [0.5, 3.0, f64::INFINITY];

/// How many cells a query reaches before it scans: always, a short line's, never.
const SCANS: [f64; 3] = [0.0, 8.0, f64::INFINITY];

/// The data's grid with every cell so many metres square — infinity for one cell — in bands so
/// high, scanning past so many cells.
fn grid(side: f64, band: f64, scan: f64) -> Arc<IndexRules> {
    Arc::new(IndexRules {
        surface_cell: side,
        body_cell: side,
        surface_band: band,
        scan_over: scan,
    })
}

/// Godot's snappedf: a value on the nearest whole step.
fn snapped(value: f64, step: f64) -> f64 {
    ((value / step) + 0.5).floor() * step
}

/// A dice's draw from low to high on a quarter-metre: edges and points on the grid's lines and
/// on each other's.
fn quarter(dice: &mut SimRng, low: f64, high: f64) -> f64 {
    snapped(dice.randf_range(low, high), 0.25)
}

fn level(dice: &mut SimRng) -> f64 {
    LEVELS[dice.randi_range(0, LEVELS.len() as i32 - 1) as usize]
}

fn seeded(seed: i64) -> SimRng {
    let mut dice = SimRng::new(0);
    dice.set_seed(seed);
    dice
}

/// A layout of a dice's: decks, stairs, walls and funnels anywhere, overlapping, with railings
/// along some of the decks' edges.
fn random_layout(dice: &mut SimRng) -> ShipLayout {
    let mut made = ShipLayout::default();
    for count in 0..12 {
        let corner_x = quarter(dice, -20.0, 15.0);
        let corner_z = quarter(dice, -8.0, 5.0);
        let size_x = quarter(dice, 1.0, 8.0);
        let size_z = quarter(dice, 1.0, 6.0);
        let area = Rect2::new(Vec2::new(corner_x, corner_z), Vec2::new(size_x, size_z));
        let height = level(dice);
        made.platforms.push(ShipPlatform {
            name: format!("p{count}"),
            area,
            height,
            ..ShipPlatform::default()
        });
        if dice.randi_range(0, 1) == 0 {
            made.railings.push(ShipRailing {
                platform: count,
                from: area.position,
                to: Vec2::new(area.end().x, area.position.y),
            });
        }
    }

    for _ in 0..5 {
        let corner_x = quarter(dice, -20.0, 15.0);
        let corner_z = quarter(dice, -8.0, 5.0);
        let size_x = quarter(dice, 1.0, 5.0);
        let size_z = quarter(dice, 1.0, 3.0);
        let area = Rect2::new(Vec2::new(corner_x, corner_z), Vec2::new(size_x, size_z));
        let axis = if dice.randi_range(0, 1) == 0 {
            RampAxis::X
        } else {
            RampAxis::Z
        };
        let start_height = level(dice);
        let end_height = start_height + quarter(dice, 0.5, 2.8);
        made.ramps.push(ShipRamp {
            area,
            axis,
            start_height,
            end_height,
            ..ShipRamp::default()
        });
    }

    for _ in 0..15 {
        let mut blocker = ShipBlocker::default();
        if dice.randi_range(0, 2) == 0 {
            blocker.shape = BlockerShape::Cylinder;
            let centre_x = quarter(dice, -20.0, 20.0);
            let centre_z = quarter(dice, -8.0, 8.0);
            blocker.centre = Vec2::new(centre_x, centre_z);
            blocker.radius = quarter(dice, 0.25, 2.0);
        } else {
            blocker.shape = BlockerShape::Box;
            let corner_x = quarter(dice, -20.0, 18.0);
            let corner_z = quarter(dice, -8.0, 6.0);
            let size_x = quarter(dice, 0.25, 6.0);
            let size_z = quarter(dice, 0.25, 3.0);
            blocker.area = Rect2::new(Vec2::new(corner_x, corner_z), Vec2::new(size_x, size_z));
        }

        blocker.bottom = level(dice);
        blocker.top = blocker.bottom + quarter(dice, 0.25, 3.0);
        made.blockers.push(blocker);
    }

    made
}

/// A point of a dice's over the layout and past its edges, above and below its decks, on a
/// quarter-metre one time in two and level with a deck one time in four.
fn point(dice: &mut SimRng) -> Vec3 {
    let x = dice.randf_range(-24.0, 24.0);
    let y = dice.randf_range(-7.0, 9.0);
    let z = dice.randf_range(-12.0, 12.0);
    let mut point = Vec3::new(x, y, z);
    if dice.randi_range(0, 3) == 0 {
        point = point.with_y(level(dice)).held();
    }

    if dice.randi_range(0, 1) == 0 {
        return Vec3::new(
            snapped(point.x, 0.25),
            snapped(point.y, 0.25),
            snapped(point.z, 0.25),
        )
        .held();
    }

    point
}

/// A number to its last bit, as text.
fn bits(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

/// Some contacts as values to compare.
fn told(contacts: &[Contact]) -> String {
    let told: Vec<String> = contacts
        .iter()
        .map(|contact| {
            format!(
                "[{} {}, {}, {}]",
                bits(contact.normal.x),
                bits(contact.normal.y),
                bits(contact.depth),
                contact.railing
            )
        })
        .collect();
    format!("[{}]", told.join(", "))
}

/// Every query the index stands behind, asked of a ship's Surfaces at two points.
fn answers(surfaces: &Surfaces, from: Vec3, to: Vec3, pose: &ShipPose) -> Vec<String> {
    let rules = deck::rules();
    let step = rules.step_height;
    let radius = rules.body_radius;
    let tall = rules.body_height;
    let eye = (Vec3::UP * rules.head_height()).held();
    vec![
        surfaces.under(from, step, Surfaces::NONE).to_string(),
        surfaces.landing(from, Surfaces::NONE).to_string(),
        bits(surfaces.ceiling(from, step)),
        told(&surfaces.obstacle_contacts(
            from,
            radius,
            tall,
            step,
            Surfaces::NONE,
            f64::INFINITY,
            -1.0,
            false,
            None,
        )),
        surfaces.blocked(from, to, tall, step).to_string(),
        surfaces
            .line_of_sight((from + eye).held(), (to + eye).held(), pose)
            .to_string(),
        told(&surfaces.airborne_rail_contacts(
            from,
            Vec2::new(to.x, to.z),
            radius,
            tall,
            rules.railing_height,
            None,
        )),
    ]
}

#[test]
fn queries_match_brute_force_on_random_layouts() {
    let mut dice = seeded(1801);
    let pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    let mut kinds = Vec::new();
    for side in SIDES {
        for band in BANDS {
            for scan in SCANS {
                kinds.push(format!("{side} m cells, {band} m bands, scan over {scan}"));
            }
        }
    }

    for layout_count in 0..6 {
        let layout = Arc::new(random_layout(&mut dice));
        let infinite = f64::INFINITY;
        let scan = Surfaces::new(
            Arc::clone(&layout),
            Some(grid(infinite, infinite, infinite)),
            None,
        );
        let mut grids = Vec::new();
        for side in SIDES {
            for band in BANDS {
                for over in SCANS {
                    grids.push(Surfaces::new(
                        Arc::clone(&layout),
                        Some(grid(side, band, over)),
                        None,
                    ));
                }
            }
        }

        for _ in 0..150 {
            let from = point(&mut dice);
            let along_x = dice.randf_range(-6.0, 6.0);
            let along_z = dice.randf_range(-6.0, 6.0);
            let mut to = (from + Vec3::new(along_x, 0.0, along_z)).held();
            if dice.randi_range(0, 3) == 0 {
                to = to.with_y(level(&mut dice)).held();
            }

            let expected = answers(&scan, from, to, &pose);
            for (at, surfaces) in grids.iter().enumerate() {
                assert_eq!(
                    answers(surfaces, from, to, &pose),
                    expected,
                    "layout {layout_count}, {}: {from:?}",
                    kinds[at]
                );
            }
        }
    }

    // The grid itself against a scan of every item: near() holds every item whose area meets
    // the box and whose heights meet the query's, and they are a scan's, in a scan's order.
    for side in SIDES {
        for band in BANDS {
            for over in SCANS {
                let mut index = SpatialIndex::new(
                    Rect2::from_xywh(-20.0, -8.0, 40.0, 16.0),
                    side,
                    Vec2::new(-6.0, 6.0),
                    band,
                    over,
                );
                let mut areas = Vec::new();
                let mut heights = Vec::new();
                for item in 0..80 {
                    let corner_x = quarter(&mut dice, -26.0, 26.0);
                    let corner_z = quarter(&mut dice, -12.0, 12.0);
                    let size_x = quarter(&mut dice, 0.0, 4.0);
                    let size_z = quarter(&mut dice, 0.0, 4.0);
                    let bottom = quarter(&mut dice, -8.0, 8.0);
                    areas.push(Rect2::new(
                        Vec2::new(corner_x, corner_z),
                        Vec2::new(size_x, size_z),
                    ));
                    heights.push(Vec2::new(bottom, bottom + quarter(&mut dice, 0.0, 4.0)));
                    let at = item as usize;
                    index.insert(item, areas[at], heights[at].x, heights[at].y);
                }

                for _ in 0..300 {
                    let corner_x = quarter(&mut dice, -28.0, 28.0);
                    let corner_z = quarter(&mut dice, -14.0, 14.0);
                    let size_x = quarter(&mut dice, 0.0, 8.0);
                    let size_z = quarter(&mut dice, 0.0, 3.0);
                    let box_ = Rect2::new(Vec2::new(corner_x, corner_z), Vec2::new(size_x, size_z));
                    let low = quarter(&mut dice, -9.0, 9.0);
                    let high = low + quarter(&mut dice, 0.0, 3.0);
                    let meets = |item: usize| {
                        heights[item].x <= high
                            && heights[item].y >= low
                            && areas[item].intersects(box_, true)
                    };
                    let scanned: Vec<i32> = (0..areas.len())
                        .filter(|&item| meets(item))
                        .map(|item| item as i32)
                        .collect();
                    let met: Vec<i32> = index
                        .near(box_, low, high)
                        .into_iter()
                        .filter(|&item| meets(item as usize))
                        .collect();
                    assert_eq!(met, scanned, "{side} m, {band} m, {over}: box {box_:?}");
                }
            }
        }
    }
}

#[test]
fn iteration_order_is_deterministic() {
    let mut dice = seeded(1802);
    let mut built: Vec<SpatialIndex> = (0..2)
        .map(|_| {
            SpatialIndex::new(
                Rect2::from_xywh(0.0, 0.0, 30.0, 10.0),
                2.0,
                Vec2::new(f64::NEG_INFINITY, f64::INFINITY),
                f64::INFINITY,
                f64::INFINITY,
            )
        })
        .collect();
    for item in 0..60 {
        let corner_x = dice.randf_range(-2.0, 30.0);
        let corner_z = dice.randf_range(-2.0, 10.0);
        let size_x = dice.randf_range(0.0, 5.0);
        let size_z = dice.randf_range(0.0, 5.0);
        let area = Rect2::new(Vec2::new(corner_x, corner_z), Vec2::new(size_x, size_z));
        for index in &mut built {
            index.insert(item, area, f64::NEG_INFINITY, f64::INFINITY);
        }
    }

    for cell in 0..built[0].cell_count() {
        let listed = built[0].in_cell(cell);
        for at in 1..listed.len() {
            assert!(
                listed[at - 1] < listed[at],
                "a cell lists its items as they went in"
            );
        }
    }

    let everywhere = (f64::NEG_INFINITY, f64::INFINITY);
    for _ in 0..200 {
        let corner_x = dice.randf_range(-4.0, 32.0);
        let corner_z = dice.randf_range(-4.0, 12.0);
        let size_x = dice.randf_range(0.0, 9.0);
        let size_z = dice.randf_range(0.0, 4.0);
        let box_ = Rect2::new(Vec2::new(corner_x, corner_z), Vec2::new(size_x, size_z));
        let first = built[0].near(box_, everywhere.0, everywhere.1);
        for at in 1..first.len() {
            assert!(first[at - 1] < first[at], "ascending, each once");
        }

        assert_eq!(
            built[1].near(box_, everywhere.0, everywhere.1),
            first,
            "a second grid built the same answers the same"
        );
        assert_eq!(
            built[0].near(box_, everywhere.0, everywhere.1),
            first,
            "asked again — a block it keeps — the same"
        );
    }

    // Bodies pressed together push apart pair by pair in seat order, each push moving the next
    // pair: a crowd on a grid of the data's cells ends every tick exactly where it ends with
    // one cell, a scan of every pair. Each pair below stands across a line of the grid, out of
    // touch as the pass begins. Of the first three, the first two overlap by 0.1 m, and pushing
    // apart carries the second into the third, a hair farther than touching; the next three
    // stand on one spot, and their first two pushes carry the second 0.7 m into the fourth,
    // 1.25 m off. The last walks and shoves.
    let body_cell = deck::grid().body_cell;
    let line = -15.0 + (8.0 * body_cell);
    let spot = Vec3::new(line - 0.825, 0.0, 0.0).held();
    let next = line + (body_cell * 2.0);
    let spots = [
        Vec3::new(next - 1.115, 0.0, 3.0),
        Vec3::new(next - 0.415, 0.0, 3.0),
        Vec3::new(next + 0.415, 0.0, 3.0),
        spot,
        spot,
        spot,
        (spot + Vec3::new(1.25, 0.0, 0.0)).held(),
        Vec3::new(next + 4.0, 0.0, -2.0),
    ];
    let mut played = [Vec::new(), Vec::new()];
    for (way, snapshots) in played.iter_mut().enumerate() {
        let config = sims::config(8, None, 1, None);
        if way == 1 {
            let infinite = f64::INFINITY;
            config.give_grid((*grid(infinite, infinite, infinite)).clone());
        }

        let mut sim = MatchSim::create(&Arc::new(config));
        for seat in 0..8 {
            sims::place(&mut sim, seat, spots[seat as usize], 90.0 * seat as f64);
        }

        let frame = sims::frame(7, Vec2::LEFT, InputFrame::SHOVE, f64::NAN);
        for _ in 0..45 {
            sims::step_frame(&mut sim, frame, 1);
            snapshots.push(sim.snapshot());
        }
    }

    for tick in 0..played[0].len() {
        assert_eq!(
            snapshots::differs(&played[0][tick], &played[1][tick]),
            "",
            "the crowd moves, pushes and shoves as without the index, tick {tick}"
        );
    }
}

#[test]
fn body_crossing_cells_is_found_from_both() {
    let everywhere = (f64::NEG_INFINITY, f64::INFINITY);
    let mut index = SpatialIndex::new(
        Rect2::from_xywh(0.0, 0.0, 10.0, 10.0),
        2.0,
        Vec2::new(everywhere.0, everywhere.1),
        f64::INFINITY,
        f64::INFINITY,
    );

    // Its circle's square from 3.7 to 4.5 along x crosses the line at 4, and the corner at
    // (4, 6) too.
    index.insert(
        0,
        Rect2::from_xywh(3.7, 5.7, 0.8, 0.8),
        everywhere.0,
        everywhere.1,
    );
    index.insert(
        1,
        Rect2::from_xywh(8.0, 8.0, 0.8, 0.8),
        everywhere.0,
        everywhere.1,
    );
    for box_ in [
        Rect2::from_xywh(3.0, 5.0, 0.5, 0.5),
        Rect2::from_xywh(4.5, 5.0, 0.5, 0.5),
        Rect2::from_xywh(3.0, 6.5, 0.5, 0.5),
        Rect2::from_xywh(4.5, 6.5, 0.5, 0.5),
    ] {
        assert_eq!(
            index.near(box_, everywhere.0, everywhere.1),
            vec![0],
            "found from the cell of {box_:?}"
        );
    }

    // Two bodies touching across a line of the bodies' grid — the flat deck's cells run from
    // x -15, every 2 m — are pushed apart, and a shove from one side lands across it.
    let mut sim = sims::sim(2, None, None);
    let line = -15.0 + (8.0 * deck::grid().body_cell);
    sims::place(&mut sim, 0, Vec3::new(line - 0.3, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(line + 0.3, 0.0, 0.0), 0.0);
    sims::step_ticks(&mut sim, 1);
    let apart = sim.state.seats[1].pos.x - sim.state.seats[0].pos.x;
    assert!(
        (apart - deck::rules().body_radius * 2.0).abs() <= 0.0001,
        "pushed apart: {apart}"
    );
    let idle = sims::frame(0, Vec2::ZERO, 0, f64::NAN);
    let mut events = sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        1,
    );
    events.extend(sims::step_frame(&mut sim, idle, 12));
    assert_eq!(
        sims::of(&events, EventKind::ShoveLanded).len(),
        1,
        "the shove lands across the line"
    );

    // A shove at nearly its full reach lands on a body whose square is wholly in the next cell:
    // the candidates come from a box grown by the reach, not by a body alone.
    let mut far = sims::sim(2, None, None);
    sims::place(&mut far, 0, Vec3::new(line - 0.6, 0.0, 0.0), 0.0);
    sims::place(&mut far, 1, Vec3::new(line + 1.0, 0.0, 0.0), 0.0);
    let mut reached = sims::step_frame(
        &mut far,
        sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        1,
    );
    reached.extend(sims::step_frame(&mut far, idle, 12));
    assert_eq!(
        sims::of(&reached, EventKind::ShoveLanded).len(),
        1,
        "a shove 0.8 m past both edges lands in the next cell"
    );
}

#[test]
fn surface_spanning_bands_is_found_from_either() {
    let mut index = SpatialIndex::new(
        Rect2::from_xywh(0.0, 0.0, 10.0, 10.0),
        2.0,
        Vec2::new(0.0, 6.0),
        3.0,
        f64::INFINITY,
    );

    // Bands every 3 m from 0, the last at 6 m and over: the first item reaches from the lowest
    // into the next, the second from the next into the last, the third the lowest.
    let area = Rect2::from_xywh(1.0, 1.0, 2.0, 2.0);
    index.insert(0, area, 2.0, 4.0);
    index.insert(1, area, 5.0, 6.0);
    index.insert(2, area, 0.0, 1.0);
    let box_ = Rect2::from_xywh(1.5, 1.5, 0.0, 0.0);
    assert_eq!(
        index.near(box_, 0.5, 1.5),
        vec![0, 2],
        "from the lower band"
    );
    assert_eq!(
        index.near(box_, 4.5, 5.5),
        vec![0, 1],
        "from the upper band"
    );
    assert_eq!(
        index.near(box_, 2.5, 3.5),
        vec![0, 1, 2],
        "from both, each once"
    );
    assert_eq!(
        index.near(box_, -9.0, -8.0),
        vec![0, 2],
        "under them all: the lowest"
    );
    assert_eq!(
        index.near(box_, 9.0, f64::INFINITY),
        vec![1],
        "over them all: the highest"
    );

    // A caller's own sum may round a hair past a band's foot: a query starting just over it
    // still meets an item whose top is just under it.
    index.insert(3, area, 2.9999999, 2.9999999);
    assert!(
        index.near(box_, 3.0000004, 3.5).contains(&3),
        "a hair under the query's foot, a band down"
    );

    // A stair from a deck up to the next crosses the bands between, and a wall stands through
    // them: a body finds the stair under its feet from either end, and the wall holds it back
    // with its feet at the wall's foot or a jump up its face.
    let mut layout = ShipLayout::default();
    for height in [0.0, 2.8] {
        layout.platforms.push(ShipPlatform {
            name: format!("deck {height}"),
            area: Rect2::from_xywh(if height == 0.0 { -6.0 } else { 4.0 }, -2.0, 2.0, 4.0),
            height,
            ..ShipPlatform::default()
        });
    }

    let stair = ShipRamp {
        area: Rect2::from_xywh(-4.0, -1.0, 8.0, 2.0),
        axis: RampAxis::X,
        start_height: 0.0,
        end_height: 2.8,
        ..ShipRamp::default()
    };
    layout.ramps.push(stair.clone());
    layout.blockers.push(ShipBlocker {
        area: Rect2::from_xywh(-4.0, 6.0, 8.0, 0.2),
        bottom: 0.0,
        top: 2.8,
        ..ShipBlocker::default()
    });
    let rules = deck::rules();
    let banded = Surfaces::new(Arc::new(layout), Some(grid(1.0, 0.5, f64::INFINITY)), None);
    for x in [-3.9, 3.9] {
        let feet = Vec3::new(x, stair.height_at(x, 0.0), 0.0).held();
        assert_eq!(
            banded.under(feet, rules.step_height, Surfaces::NONE),
            banded.ramp_surface(0),
            "on it at {x}"
        );
    }

    for y in [0.0, 2.0] {
        let beside = Vec3::new(0.0, y, 6.0 - (rules.body_radius * 0.5)).held();
        let contacts = banded.obstacle_contacts(
            beside,
            rules.body_radius,
            rules.body_height,
            rules.step_height,
            Surfaces::NONE,
            f64::INFINITY,
            -1.0,
            false,
            None,
        );
        assert_eq!(contacts.len(), 1, "the wall holds back feet at {y} m");
    }
}

#[test]
fn long_line_scans_as_the_grid_gathers() {
    // The fixture's surfaces, each from its foot to its top, on a grid of bands and on one
    // that scans every line past eight cells.
    let layout = Arc::new(titanic_scale::layout());
    let bounds = SpatialIndex::bounds_of(&layout);
    let heights = SpatialIndex::heights_of(&layout);
    let mut grid = SpatialIndex::new(bounds, 1.0, heights, 3.0, f64::INFINITY);
    let mut scans = SpatialIndex::new(bounds, 1.0, heights, 3.0, 8.0);
    let mut areas = Vec::new();
    let mut extents = Vec::new();
    for platform in &layout.platforms {
        areas.push(platform.area);
        extents.push(Vec2::new(platform.height, platform.height).held());
    }

    for ramp in &layout.ramps {
        areas.push(ramp.area);
        extents.push(Vec2::new(ramp.start_height, ramp.end_height).held());
    }

    for blocker in &layout.blockers {
        let square = Vec2::new(blocker.radius, blocker.radius).held();
        let round = Rect2::new(blocker.centre - square, square * 2.0);
        areas.push(if blocker.shape == BlockerShape::Box {
            blocker.area
        } else {
            round
        });
        extents.push(Vec2::new(blocker.bottom, blocker.top).held());
    }

    for (item, area) in areas.iter().enumerate() {
        grid.insert(item as i32, *area, extents[item].x, extents[item].y);
        scans.insert(item as i32, *area, extents[item].x, extents[item].y);
    }

    let mut dice = seeded(1803);
    let pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    let eye = (Vec3::UP * deck::rules().head_height()).held();
    let infinite = f64::INFINITY;
    let scan = Surfaces::new(
        Arc::clone(&layout),
        Some(self::grid(infinite, infinite, infinite)),
        None,
    );
    let banded = Surfaces::new(
        Arc::clone(&layout),
        Some(self::grid(1.0, 3.0, infinite)),
        None,
    );
    let falling_back = Surfaces::new(Arc::clone(&layout), Some(self::grid(1.0, 3.0, 8.0)), None);
    for _ in 0..60 {
        let level = dice.randi_range(0, titanic_scale::DECKS - 1) - titanic_scale::MAIN;
        let deck = level as f64 * titanic_scale::DECK_SPACING;
        let from_x = dice.randf_range(-130.0, 70.0);
        let from_z = dice.randf_range(-13.0, 13.0);
        let from = Vec3::new(from_x, deck, from_z).held();
        let along_x = dice.randf_range(10.0, 60.0);
        let along_z = dice.randf_range(-6.0, 6.0);
        let to = (from + Vec3::new(along_x, 0.0, along_z)).held();
        let box_ = Rect2::new(Vec2::new(from.x, from.z), Vec2::ZERO).expand(Vec2::new(to.x, to.z));
        let scanned = scans.near(box_, deck, deck + 1.7);
        assert_eq!(
            scanned.len(),
            areas.len(),
            "a line past eight cells is handed everything"
        );
        let meets = |items: Vec<i32>| -> Vec<i32> {
            items
                .into_iter()
                .filter(|&item| {
                    let at = item as usize;
                    extents[at].x <= deck + 1.7
                        && extents[at].y >= deck
                        && areas[at].intersects(box_, true)
                })
                .collect()
        };
        let gathered = meets(grid.near(box_, deck, deck + 1.7));
        assert_eq!(
            meets(scanned),
            gathered,
            "a {:.0} m line meets the same, in the same order",
            box_.size.x
        );
        let (eye_from, eye_to) = ((from + eye).held(), (to + eye).held());
        let seen = scan.line_of_sight(eye_from, eye_to, &pose);
        assert_eq!(
            banded.line_of_sight(eye_from, eye_to, &pose),
            seen,
            "through the grid"
        );
        assert_eq!(
            falling_back.line_of_sight(eye_from, eye_to, &pose),
            seen,
            "scanning"
        );
    }
}

#[test]
fn along_a_line_every_item_meeting_it_is_among_those_found() {
    // along() hands a long line the items of its stretches' boxes, a short one near()'s own:
    // every item whose area meets the line and whose heights meet the band is there, whatever
    // the line's length and slant.
    let mut dice = seeded(2026);
    let bounds = Rect2::from_xywh(0.0, 0.0, 60.0, 30.0);
    let mut grid = SpatialIndex::new(bounds, 1.0, Vec2::new(0.0, 12.0), 2.8, 256.0);
    let mut areas = Vec::new();
    let mut extents = Vec::new();
    for item in 0..400 {
        let at_x = dice.randf_range(0.0, 58.0);
        let at_z = dice.randf_range(0.0, 28.0);
        let size_x = dice.randf_range(0.05, 6.0);
        let size_z = dice.randf_range(0.05, 3.0);
        let bottom = dice.randf_range(0.0, 10.0);
        areas.push(Rect2::new(Vec2::new(at_x, at_z), Vec2::new(size_x, size_z)));
        extents.push(Vec2::new(bottom, bottom + dice.randf_range(0.0, 2.0)).held());
        let at = item as usize;
        grid.insert(item, areas[at], extents[at].x, extents[at].y);
    }

    let mut long_lines = 0;
    for line in 0..300 {
        let start_x = dice.randf_range(0.0, 60.0);
        let start_z = dice.randf_range(0.0, 30.0);
        let start = Vec2::new(start_x, start_z);
        let end_x = dice.randf_range(0.0, 60.0);
        let end_z = dice.randf_range(0.0, 30.0);
        let mut end = Vec2::new(end_x, end_z);
        if line % 3 == 0 {
            end = (start + (end - start).held().limit_length(1.5).held()).held();
        }

        let low = dice.randf_range(0.0, 9.0);
        let high = low + 1.7;
        let found = grid.along(start, end, low, high);
        if start.distance_to(end) <= 2.0 {
            let box_ = Rect2::new(start, Vec2::ZERO).expand(end);
            assert_eq!(
                found,
                grid.near(box_, low, high),
                "a short line: its box's own"
            );
            continue;
        }

        long_lines += 1;
        for (item, area) in areas.iter().enumerate() {
            if extents[item].y < low || extents[item].x > high {
                continue;
            }

            if PlaneShapes::segment_meets_rect(start, end, *area) {
                assert!(
                    found.contains(&(item as i32)),
                    "line {line} meets item {item}: found"
                );
            }
        }
    }

    assert!(long_lines > 100, "long lines among them");
}
