//! Her rudder and screw on a stern frame (SternGear): deadwood and a sole piece hold them to her
//! keel (Unity's SternFrameTests); her anchors and keel bar (HullGear) beside them.

mod common;

use drawing::bodywork;
use drawing::fittings::{Fittings, Placement};
use drawing::hull_gear::{self, HullGear};
use drawing::hull_shape::HullShape;
use drawing::paint::ShipPaint;
use drawing::ship_drawing;
use drawing::stern_gear::SternGear;

/// Her rudder is a blade, not a box (ADR 0041): streamlined across, thickest a third of its
/// chord aft of its round fore edge and thin at its after edge; and over her screw's aperture
/// her stern frame closes up into her bottom from the rudder's stock to her sternpost, so the
/// rudder hangs on her and not off her past an open slot under her counter.
#[test]
fn her_rudder_is_a_blade_hung_under_her_counter() {
    for name in ["titanic", "steamer"] {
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
            // Its arch is painted by height: her bottom's paint under her boot line, her
            // topsides' over it.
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

/// Her rudder and its stern frame are painted by height as her shell is (ADR 0043): her bottom's
/// paint under her boot line, her topsides' over it, so the Titanic's rudder shows no red over
/// the sea under her counter; laid out on her paint up from her boot line and far along from
/// her shell's, so her livery's bands run onto it and nothing laid along her shell does.
#[test]
fn her_rudder_is_painted_by_height() {
    for name in ["titanic", "steamer", "freighter"] {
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

/// Her rudder and her screw hang on a stern frame, not on nothing (#166): along her centreline,
/// from the rudder's fore edge forward to where her run comes down to the rudder's foot, her
/// bottom's paint runs unbroken low under her — her sole piece under the screw, her deadwood up
/// into her bottom —, so lifted out of the sea they are hers.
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

/// A steamer turns a screw and a barque under sail none; her anchors hang either side of her
/// bow over her waterline, where her last section leaves room for a hawse (the steamer's and
/// the barque's; the Titanic's last of 419 sections is her stem, too fine for one, as in
/// Unity's rule).
#[test]
fn her_screw_and_her_anchors_are_dressed() {
    for (name, screwed) in [("steamer", true), ("barque", false), ("titanic", true)] {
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
        if name != "titanic" {
            assert_eq!(anchors, 2, "{name}'s anchors");
        }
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
