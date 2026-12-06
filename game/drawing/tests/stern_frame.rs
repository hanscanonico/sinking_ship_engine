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
