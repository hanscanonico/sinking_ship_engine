//! Every ship drawn with a ship's lines (Unity's `HullLinesTests`): where her stern stands
//! square, a counter rising out of the sea to a taffrail (HullShape.Counter); a ship under
//! sail's stem sweeping forward up from her forefoot and her waist bulwarked too
//! (HullShape.Sail); and all of it inside her data's shell but that bulwark, her decks and
//! rails within it.

mod common;

use drawing::hull_shape::{self, HullShape};
use sim::ship_layout::ShipLayout;

/// How far a station put in between two of hers may stand past the breadth read off her two
/// lines at its height: her loft between rings is drawn along their lengths, not height by
/// height.
const LOFT: f64 = 0.15;

fn plain(layout: &ShipLayout) -> HullShape {
    HullShape::new(layout.structure.as_ref().unwrap(), false, true, None)
}

/// Her stations run aft to forward, each at or forward of the last, in every ship, drawn
/// plain or with her lines: what lets her shell find the two about a point by halves.
#[test]
fn her_stations_run_aft_to_forward() {
    for name in [
        "barque",
        "ferry",
        "freighter",
        "small_titanic",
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

/// Nothing of her drawn shell stands outside her data's, under her data's sheer; her decks
/// and rails stand within it.
fn inside(layout: &ShipLayout, plain: &HullShape, lines: &HullShape) {
    let structure = layout.structure.as_ref().unwrap();
    let aft = lines.stations[0];
    let fore = lines.stations[lines.stations.len() - 1];
    let mut x = aft + 0.05;
    while x < fore {
        // Under the lower of her data's two sheers about x: over it, at a step, her waist's
        // bulwark stands.
        let next = plain.stations.iter().position(|&s| s >= x).unwrap();
        let sheer = top(plain, next - 1).min(top(plain, next));
        let mut y = structure.keel_y;
        while y < sheer - 0.05 {
            for way in [-1, 1] {
                let drawn = lines.breadth(x, y, way);
                let data = plain.breadth(x, y, way).max(envelope(plain, next, y, way));
                // Where her data's side stops at a step in her sheer, the waist's bulwark
                // stands over it. In a bay her stem closes, her drawn station fore of x cut
                // away at y, the shell runs in onto the stem.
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

    // Her decks and rails stand within it.
    for platform in &layout.platforms {
        let area = platform.area;
        for x in [area.position.x + 0.01, area.end().x - 0.01] {
            for z in [area.position.y, area.end().y] {
                let way = if z > 0.0 { 1 } else { -1 };
                let reach = lines.breadth(x, platform.height - 0.05, way);
                let data = plain.breadth(x, platform.height - 0.05, way);
                if !data.is_nan() {
                    // A deck her data stands past its own shell is brought in by the drawing,
                    // as it ever was.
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

/// The further out of her data's two sections about x at a height: her ends are faired
/// between them, never past it (HullShape.Fair).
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

/// The Titanic's counter closes round in plan onto her sternpost (ADR 0041): her data rounds
/// her stern in under her poop but its last section stood 3.7 m broad and flat across, a box.
/// Her breadth at her sheer runs from nothing at her end out to her data's last section's,
/// steepest at her end, and on out as her data has it; a stern her data keeps square (the
/// freighter's, the small Titanic's) is left square.
#[test]
fn the_titanics_counter_closes_round_in_plan() {
    let widest = |shape: &HullShape, station: usize| {
        shape.lines[0][station]
            .iter()
            .fold(0.0f64, |w, p| w.max(p.x.abs()))
    };
    let layout = common::load_ship("titanic");
    let shape = HullShape::of(&layout);
    let data = plain(&layout);
    assert!(widest(&shape, 0) < 1e-6, "her end on her centreline");
    let last = shape
        .stations
        .iter()
        .position(|&x| (x - data.stations[1]).abs() < 1e-9)
        .expect("her data's last section a station still");
    assert!(last > 5, "the round in stations of its own: {last}");
    assert!((widest(&shape, last) - widest(&data, 1)).abs() < 1e-6);
    let mut slope = f64::INFINITY;
    for station in 1..=last {
        let run = shape.stations[station] - shape.stations[station - 1];
        let rise = widest(&shape, station) - widest(&shape, station - 1);
        assert!(rise > 0.0, "out from her centreline at station {station}");
        // A curve, not a flat across: leaning out the less the further from her end.
        assert!(
            rise / run <= slope + 1e-6,
            "rounding in at station {station}"
        );
        slope = rise / run;
    }
    // Her paint runs round it: her sternpost the furthest aft of her `u`.
    let at = shape.stern_u().expect("her stern closes");
    assert!(at < shape.stations[0] - 2.0, "{at}");
    assert!(shape.round_reach() > 8.0, "{}", shape.round_reach());

    for name in ["freighter", "small_titanic"] {
        let layout = common::load_ship(name);
        let shape = HullShape::of(&layout);
        assert!(widest(&shape, 0) > 1.0, "{name}: square across");
        assert!(shape.stern_u().is_none(), "{name}");
        assert_eq!(shape.paint_u(shape.stations[0]), shape.stations[0]);
    }
}
