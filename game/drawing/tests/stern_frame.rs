//! Her rudder and screw on a stern frame (Unity's SternFrameTests), her anchors beside them.

use crate::common;

use drawing::bodywork;
use drawing::fittings::{Fittings, Placement};
use drawing::hull_gear::{self, HullGear};
use drawing::hull_shape::HullShape;
use drawing::paint::ShipPaint;
use drawing::ship_drawing;
use drawing::stern_frame::SternFrame;
use drawing::stern_gear::SternGear;
use sim::ship_layout::ShipLayout;
use sim::sinking::piece_structure::PieceStructure;

/// ADR 0041: not a box, and her frame closes up over the screw's aperture, no open slot.
#[test]
fn her_rudder_is_a_blade_hung_under_her_counter() {
    for name in ["freighter", "steamer"] {
        let layout = common::ship(name);
        let shape = HullShape::of(&layout);
        let gear = SternGear::of(&layout, Some(&shape)).expect("her stern gear");
        let mut mesh = drawing::MeshBuilder::new(ship_drawing::PAINTS);
        gear.draw(&mut mesh);
        let (points, triangles) = mesh.to_mesh();
        let bottom = &triangles[ShipPaint::HullBottom.index()];
        let fore = gear.rudder_head[gear.rudder_head.len() - 1].x;
        let aft = gear.rudder_head[0].x;
        let chord = fore - aft;
        // The blade's thickness across at a share of its chord from its fore edge, low on it.
        let thick = |share: f64| -> f32 {
            let x = (fore - share * chord) as f32;
            let y = (gear.rudder_foot + 0.3) as f32;
            bottom
                .iter()
                .map(|&at| points[at as usize].pos)
                .filter(|p| (p[0] - x).abs() < 0.04 * chord as f32 && (p[1] - y).abs() < 1.0)
                .filter(|p| p[0] < fore as f32 + 1e-3 && p[0] > aft as f32 - 1e-3)
                .map(|p| p[2].abs())
                .fold(0.0, f32::max)
        };
        let most = thick(0.3);
        assert!(most > 0.03, "{name}: {most}");
        assert!(thick(0.99) < 0.5 * most, "{name}: thin at its after edge");
        assert!(thick(0.01) < 0.9 * most, "{name}: round at its fore edge");

        if gear.screw > 0.0 {
            // Up from over the screw's sweep into her bottom, between the rudder and her post.
            let reach = drawing::stern_gear::BLADE_REACH + drawing::stern_gear::HUB;
            let top = gear.hub_at.y + reach * gear.screw;
            let x = (fore + gear.skeg_aft) * 0.5;
            // Its arch is painted by height, either side of her boot line.
            let topsides = &triangles[ShipPaint::Hull.index()];
            let arch = bottom.as_chunks::<3>().0.iter();
            let held = arch.chain(topsides.as_chunks::<3>().0).any(|corner| {
                let [a, b, c] = [0, 1, 2].map(|i| points[corner[i] as usize].pos);
                let least = a[0].min(b[0]).min(c[0]) as f64;
                let most = a[0].max(b[0]).max(c[0]) as f64;
                let high = a[1].max(b[1]).max(c[1]) as f64;
                let low = a[1].min(b[1]).min(c[1]) as f64;
                least <= x && most >= x && low > top && high >= shape.keel(x) - 1e-3
            });
            assert!(held, "{name}: an open slot over her screw at x {x:.2}");
        }
    }
}

/// Never a slab standing off behind her: its after edge under her stern, but for a hand's breadth.
#[test]
fn her_rudder_hangs_under_her_stern_and_a_screw_turns_before_it() {
    for name in ["tug", "trawler", "steamer", "ferry", "freighter"] {
        let layout = common::ship(name);
        let shape = HullShape::of(&layout);
        let gear = SternGear::of(&layout, Some(&shape)).expect("her stern gear");
        let (aft, fore) = (
            gear.rudder_head[0].x,
            gear.rudder_head[gear.rudder_head.len() - 1].x,
        );
        let past = shape.stations[0] - aft;
        println!("{name}: {past:.2} past her stern, {:.2} long", fore - aft);
        assert!(past < 0.12 * gear.scale, "{name}: {past:.2} m past her");
        assert!(fore - aft > 0.4 * gear.scale, "{name}: too narrow to steer");
        assert!(gear.screw > 0.5, "{name}: a screw of {:.2}", gear.screw);
        assert!(gear.hub_at.x > fore, "{name}: her screw before her rudder");
    }
}

/// As her shell is (ADR 0043): no red over the sea, nothing laid along her.
#[test]
fn her_rudder_is_painted_by_height() {
    for name in ["steamer", "freighter"] {
        let layout = common::ship(name);
        let shape = HullShape::of(&layout);
        let gear = SternGear::of(&layout, Some(&shape)).expect("her stern gear");
        let boot =
            layout.structure.as_ref().unwrap().waterline_y + drawing::hull_drawing::BOOT_ABOVE;
        let mut mesh = drawing::MeshBuilder::new(ship_drawing::PAINTS);
        gear.draw(&mut mesh);
        let (points, triangles) = mesh.to_mesh();
        let head = gear
            .rudder_head
            .iter()
            .map(|p| p.y)
            .fold(f64::MIN, f64::max);
        assert!(head > boot, "{name}: her rudder's head over her boot line");
        let fore = gear.rudder_head[gear.rudder_head.len() - 1].x as f32;
        let aft = gear.rudder_head[0].x as f32;
        println!("{name}: rudder {aft:.2}..{fore:.2}, head {head:.2}, boot line {boot:.2}");
        let on_rudder = |p: [f32; 3]| p[0] >= aft - 1e-3 && p[0] <= fore + 1e-3;
        for (paint, under) in [(ShipPaint::HullBottom, true), (ShipPaint::Hull, false)] {
            let corners: Vec<_> = triangles[paint.index()]
                .iter()
                .map(|&at| &points[at as usize])
                .filter(|corner| on_rudder(corner.pos))
                .collect();
            assert!(!corners.is_empty(), "{name}: {paint:?} on her rudder");
            for corner in corners {
                let y = corner.pos[1] as f64;
                if under {
                    assert!(y <= boot + 1e-3, "{name}: her bottom's paint at {y:.2}");
                } else {
                    assert!(y >= boot - 1e-3, "{name}: her topsides' paint at {y:.2}");
                    let v = corner.uv[1] as f64;
                    assert!(
                        (v - (y - boot)).abs() < 1e-3,
                        "{name}: v up from her boot line"
                    );
                    assert!(
                        corner.uv[0] < -1000.0,
                        "{name}: laid far from her shell's u"
                    );
                }
            }
        }
    }
}

/// Her bottom's paint runs unbroken from the rudder forward to where her run comes down.
#[test]
fn her_rudder_hangs_on_a_frame_down_to_her_keel() {
    for name in ["steamer", "trawler", "tug", "barque"] {
        let layout = common::ship(name);
        let shape = HullShape::of(&layout);
        let gear = SternGear::of(&layout, Some(&shape)).expect("her stern gear");
        let body = ship_drawing::body_builder(&layout, &bodywork::threads);
        let (points, triangles) = body.to_mesh();
        let bottom = &triangles[ShipPaint::HullBottom.index()];

        // Where her drawn bottom first comes down to the rudder's foot, on her centreline.
        let mut keel = f64::NAN;
        for station in 1..shape.stations.len() {
            let near = shape.lines[0][station - 1][0].y;
            let far = shape.lines[0][station][0].y;
            if far <= gear.rudder_foot && near > gear.rudder_foot {
                keel = shape.stations[station - 1]
                    + (shape.stations[station] - shape.stations[station - 1])
                        * (near - gear.rudder_foot)
                        / (near - far);
                break;
            }
        }
        let from = gear.rudder_head[gear.rudder_head.len() - 1].x;
        assert!(
            keel > from,
            "{name}: her keel comes down forward of her rudder"
        );
        let mut x = from + 0.05;
        while x < keel - 0.05 {
            let held = bottom.as_chunks::<3>().0.iter().any(|corner| {
                let [a, b, c] = [0, 1, 2].map(|i| points[corner[i] as usize].pos);
                let least = a[0].min(b[0]).min(c[0]) as f64;
                let most = a[0].max(b[0]).max(c[0]) as f64;
                let low = a[1].min(b[1]).min(c[1]) as f64;
                let wide = a[2].abs().max(b[2].abs()).max(c[2].abs());
                least <= x && most >= x && wide < 0.3 && low < gear.rudder_foot + 0.3
            });
            assert!(held, "{name}: nothing of her stern frame at x {x:.2}");
            x += 0.1;
        }
    }
}

/// Once she breaks, her aft piece keeps her stern whole: rudder and screws where hers are.
#[test]
fn her_aft_piece_keeps_her_stern_gear() {
    let (config, schedule) = crate::sinking_common::sim("titanic", "1701");
    let layout = &config.ship;
    assert!(schedule.piece_count() > 1, "the Titanic breaks");
    let drawn = |layout: &ShipLayout| {
        let shape = HullShape::of(layout);
        let frame = SternFrame::of(layout, Some(&shape)).expect("her stern frame");
        let mut mesh = drawing::MeshBuilder::new(ship_drawing::PAINTS);
        frame.draw(&mut mesh);
        let corners = mesh.to_mesh().0;
        corners.iter().map(|c| c.pos).collect::<Vec<[f32; 3]>>()
    };
    let whole = drawn(layout);
    let ends = PieceStructure::span_of(layout.structure.as_ref().expect("her structure"));
    let mut aft = None;
    for piece in 1..schedule.piece_count() {
        let span = schedule.span_of(piece);
        if PieceStructure::cuts(span.x, ends) {
            continue;
        }
        let part = sim::pieces::Pieces::cut(
            layout,
            Some(&schedule.structure_of(piece)),
            span,
            ends,
            config.sea().tear,
            &mut Vec::new(),
            true,
        );
        assert!(!HullShape::of(&part).torn_aft, "piece {piece}: torn aft");
        let hers = drawn(&part);
        assert_eq!(hers.len(), whole.len(), "piece {piece}");
        let off = |(a, b): (&[f32; 3], &[f32; 3])| (0..3).any(|at| (a[at] - b[at]).abs() > 1e-2);
        assert!(!hers.iter().zip(&whole).any(off), "piece {piece}");
        aft = Some(piece);
    }
    assert!(aft.is_some(), "a piece runs to her stern");
}

#[test]
fn her_screw_and_her_anchors_are_dressed() {
    for (name, screwed) in [("steamer", true), ("barque", false)] {
        let layout = common::ship(name);
        let shape = HullShape::of(&layout);
        let gear = SternGear::of(&layout, Some(&shape)).expect("her stern gear");
        assert_eq!(gear.screw > 0.0, screwed, "{name}'s screw");
        assert!(
            HullGear::of(&layout, Some(&shape)).is_some(),
            "{name}'s hull gear"
        );
        let kit = drawing::fittings::EveryPart;
        let mut fittings = Fittings::new(&kit, &layout, ship_drawing::indoors(&layout));
        hull_gear::dress(&mut fittings);
        let placed: Vec<&Placement> = fittings.placements.iter().collect();
        let anchors = placed
            .iter()
            .filter(|p| p.part == hull_gear::ANCHOR)
            .count();
        let propellers = placed
            .iter()
            .filter(|p| p.part == drawing::stern_gear::PROPELLER)
            .count();
        println!("{name}: {anchors} anchors, {propellers} propellers");
        assert_eq!(anchors, 2, "{name}'s anchors");
        assert_eq!(propellers, usize::from(screwed), "{name}'s propeller");
        let waterline = layout.structure.as_ref().expect("structure").waterline_y;
        for anchor in placed.iter().filter(|p| p.part == hull_gear::ANCHOR) {
            let at = drawing::axes::to_sim(anchor.place.w_axis.truncate());
            assert!(
                at.y >= waterline - 0.01,
                "{name}: an anchor under her waterline"
            );
        }
    }
}
