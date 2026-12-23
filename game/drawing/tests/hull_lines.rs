//! Her lines stay inside her data's shell, but for a sailing ship's waist bulwark.

use crate::common;

use drawing::hull_shape::{self, HullShape};
use sim::ship_layout::ShipLayout;

/// Her loft between rings is drawn along their lengths, not height by height.
const LOFT: f64 = 0.15;

fn plain(layout: &ShipLayout) -> HullShape {
    HullShape::new(layout.structure.as_ref().unwrap(), false, true, None)
}

/// What lets her shell find the two stations about a point by halves.
#[test]
fn her_stations_run_aft_to_forward() {
    for name in [
        "barque",
        "ferry",
        "freighter",
        "steamer",
        "titanic",
        "trawler",
        "tug",
    ] {
        let layout = common::load_ship(name);
        for shell in [HullShape::of(&layout), plain(&layout)] {
            assert!(shell.stations.len() > 1, "{name} has stations");
            for index in 1..shell.stations.len() {
                assert!(
                    shell.stations[index] >= shell.stations[index - 1],
                    "{name}'s station {index}"
                );
            }
        }
    }
}

#[test]
fn the_barque_has_a_counter_a_clipper_stem_and_a_bulwarked_waist() {
    let layout = common::load_ship("barque");
    let structure = layout.structure.as_ref().unwrap();
    let plain = plain(&layout);
    let lines = HullShape::of(&layout);
    let aft = lines.stations[0];
    let fore = lines.stations[lines.stations.len() - 1];

    // Her counter: her drawn bottom at her taffrail stands over the sea, as her data's does not.
    assert!(plain.keel(aft) < structure.waterline_y);
    assert!(
        lines.keel(aft) > structure.waterline_y + 1.0,
        "a transom down into the sea"
    );

    // Her stem: at her stemhead it stands, under it she is cut away aft, by more the lower.
    assert!(
        lines.keel(fore) > plain.keel(fore) + 1.0,
        "a stem upright over the water"
    );
    assert!(
        lines.breadth(fore - 0.5, structure.waterline_y, 1).is_nan(),
        "her stem not swept back at the waterline"
    );

    // Her waist: a bulwark over her main deck, no higher than her poop.
    assert!((lines.sheer(2.0) - (plain.sheer(2.0) + hull_shape::SAIL_BULWARK)).abs() < 1e-6);
    inside(&layout, &plain, &lines);
}

#[test]
fn her_stern_stands_over_the_sea_inside_her_data() {
    for name in ["steamer", "freighter", "trawler", "tug", "ferry", "titanic"] {
        let layout = common::load_ship(name);
        let structure = layout.structure.as_ref().unwrap();
        let plain = plain(&layout);
        let lines = HullShape::of(&layout);
        let aft = lines.stations[0];
        assert!(
            lines.keel(aft) > structure.waterline_y,
            "{name}: a transom down into the sea"
        );
        inside(&layout, &plain, &lines);
    }
}

fn inside(layout: &ShipLayout, plain: &HullShape, lines: &HullShape) {
    let structure = layout.structure.as_ref().unwrap();
    let aft = lines.stations[0];
    let fore = lines.stations[lines.stations.len() - 1];
    let mut x = aft + 0.05;
    while x < fore {
        // Over the lower of her data's two sheers about x, at a step, her waist's bulwark stands.
        let next = plain.stations.iter().position(|&s| s >= x).unwrap();
        let sheer = top(plain, next - 1).min(top(plain, next));
        let mut y = structure.keel_y;
        while y < sheer - 0.05 {
            for way in [-1, 1] {
                let drawn = lines.breadth(x, y, way);
                let data = plain.breadth(x, y, way).max(envelope(plain, next, y, way));
                // In a bay her stem closes, the shell runs in onto the stem.
                let drawn_next = lines.stations.iter().position(|&s| s >= x).unwrap();
                let side = if way > 0 { 0 } else { 1 };
                let closed = HullShape::at(&lines.lines[side][drawn_next], y, way as f64);
                // C#'s Math.Max of NaN is NaN: so is data where her plain breadth is.
                let data = if plain.breadth(x, y, way).is_nan() {
                    f64::NAN
                } else {
                    data
                };
                if !drawn.is_nan() && !data.is_nan() && !closed.is_nan() {
                    assert!(
                        drawn <= data + LOFT,
                        "drawn outside her data at x {x}, y {y}"
                    );
                }
            }
            y += 0.2;
        }
        x += 0.25;
    }

    for platform in &layout.platforms {
        let area = platform.area;
        for x in [area.position.x + 0.01, area.end().x - 0.01] {
            for z in [area.position.y, area.end().y] {
                let way = if z > 0.0 { 1 } else { -1 };
                let reach = lines.breadth(x, platform.height - 0.05, way);
                let data = plain.breadth(x, platform.height - 0.05, way);
                if !data.is_nan() {
                    // A deck her data stands past its own shell is brought in by the drawing.
                    assert!(
                        reach >= z.abs().min(data) - 1e-6,
                        "{} past her drawn shell at x {x}",
                        platform.name
                    );
                }
            }
        }
    }
}

/// Her ends are faired between her data's two sections, never past them (HullShape.Fair).
fn envelope(shape: &HullShape, next: usize, y: f64, way: i32) -> f64 {
    let side = if way > 0 { 0 } else { 1 };
    let aft = HullShape::at(&shape.lines[side][next - 1], y, way as f64);
    let fore = HullShape::at(&shape.lines[side][next], y, way as f64);
    (if aft.is_nan() { 0.0 } else { aft }).max(if fore.is_nan() { 0.0 } else { fore })
}

fn top(shape: &HullShape, station: usize) -> f64 {
    let line = &shape.lines[0][station];
    line[line.len() - 1].y
}

fn widest(shape: &HullShape, station: usize) -> f64 {
    let line = &shape.lines[0][station];
    line.iter().fold(0.0, |w, p| w.max(p.x.abs()))
}

/// ADR 0041; a stern her data keeps square (the freighter's) is left square.
#[test]
fn the_steamers_paint_runs_round_her_counter() {
    let shape = HullShape::of(&common::load_ship("steamer"));
    assert!(widest(&shape, 0) < 1e-6, "her end on her centreline");
    let at = shape.stern_u().expect("her stern closes");
    assert!(at < shape.stations[0] - 0.5, "{at}");
    assert!(shape.round_reach() > 2.0, "{}", shape.round_reach());

    let freighter = HullShape::of(&common::load_ship("freighter"));
    assert!(widest(&freighter, 0) > 2.0, "the freighter's square across");
    assert!(freighter.stern_u().is_none());
}

/// As her builders drew it (ADR 0385).
#[test]
fn the_titanics_counter_rounds_in_to_a_narrow_plate() {
    let layout = common::load_ship("titanic");
    let shape = HullShape::of(&layout);
    let aft = shape.stations[0];
    assert!((1.0..2.0).contains(&widest(&shape, 0)), "her end's plate");
    let round = shape.stations.iter().take_while(|&&x| x < aft + 5.0);
    let round = round.count();
    assert!(round > 12, "{round} stations round it");
    let breadth = |station: usize| widest(&shape, station);
    for station in 1..round {
        let rise = breadth(station) - breadth(station - 1);
        assert!(rise > -1e-6, "in again at station {station}");
    }
    // A curve: it leans out as much in its first metre as in the four after it.
    let out = |x: f64| shape.breadth(aft + x, 3.0, 1);
    let (first, rest) = (out(1.0) - out(0.05), out(5.0) - out(1.0));
    assert!(first > 0.6 * rest, "{first} then {rest}");
    // Her paint runs round it, not squeezed into her length.
    assert!(shape.paint_u(aft) < aft - 2.0, "{}", shape.paint_u(aft));
}
