//! The Titanic's outside held to her builders' plates and her photographs (ADR 0385).

use crate::common;

use drawing::axes;
use drawing::bodywork;
use drawing::fittings::{EveryPart, Fittings, Placement};
use drawing::hull_gear;
use drawing::hull_shape::HullShape;
use drawing::open_beams;
use drawing::rail_paths::RailPaths;
use drawing::rig_fittings as rig;
use drawing::screens;
use drawing::ship_drawing;
use drawing::ship_looks;
use drawing::spars;
use drawing::stern_frame::{SternFrame, MIDDLE_PROPELLER, WING_PROPELLER};
use drawing::stern_gear::{SternGear, PROPELLER};
use drawing::titanic_fittings;
use drawing::traced_lights;
use sim::brawl_rules::BrawlRules;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

const HER_COUNTER: f64 = -113.0;

fn her() -> Arc<ShipLayout> {
    common::ship("titanic")
}

fn hull_dressed(layout: &Arc<ShipLayout>) -> Vec<Placement> {
    let mut fittings = Fittings::new(&EveryPart, layout, ship_drawing::indoors(layout));
    hull_gear::dress(&mut fittings);
    fittings.placements
}

fn foot(placement: &Placement) -> Vec3 {
    axes::to_sim(placement.place.w_axis.truncate())
}

#[test]
fn her_stern_frame_stands_clear_of_her_screws() {
    let layout = her();
    let shape = HullShape::of(&layout);
    assert!(SternFrame::of(&layout, Some(&shape)).is_some());
    assert!(SternGear::of(&layout, Some(&shape)).is_none(), "one stern");
    let looks = ship_looks::of("titanic").stern_frame.as_ref().unwrap();
    let [x, y] = looks.rudder[looks.rudder.len() - 1];
    assert!(
        y <= shape.keel(x) + 1.0,
        "her rudder's head up in her counter"
    );
    for screw in looks.screws {
        let [x, y, z] = screw.at;
        if z == 0.0 {
            let foot = looks.aperture[1];
            assert!(y + screw.reach < shape.keel(x), "her middle screw's arch");
            assert!(y - screw.reach > foot, "its sole piece");
            assert!(x > looks.post[1] && x < looks.aperture[0]);
        } else {
            let mut turn = 0.0f64;
            while turn < std::f64::consts::TAU {
                let (up, out) = (y + screw.reach * turn.sin(), z + screw.reach * turn.cos());
                let side = shape.breadth(x, up, z.signum() as i32);
                assert!(side.is_nan() || side < out.abs() - 0.05, "a wing blade");
                turn += 0.1;
            }
        }
    }
}

#[test]
fn she_has_three_screws_and_her_anchors_hove_up() {
    let layout = her();
    let placed = hull_dressed(&layout);
    let count = |part: &str| placed.iter().filter(|p| p.part == part).count();
    assert_eq!((count(MIDDLE_PROPELLER), count(WING_PROPELLER)), (1, 2));
    assert_eq!(count(PROPELLER), 0, "none of four blades");
    assert_eq!(
        (count(hull_gear::HOVE_UP), count(hull_gear::ANCHOR)),
        (2, 0)
    );
    // The one part a side turns the other way from its fellow.
    let hands = placed.iter().filter(|p| p.part == WING_PROPELLER);
    let turned: f32 = hands.map(|p| p.place.determinant().signum()).sum();
    assert_eq!(turned, 0.0, "her wing screws turn against each other");
}

/// On her plating, read the right way round from outboard of either bow and from astern.
#[test]
fn her_name_is_on_her_bows_and_her_counter() {
    let layout = her();
    let shape = HullShape::of(&layout);
    let letters: Vec<Placement> = hull_dressed(&layout)
        .into_iter()
        .filter(|p| p.part.starts_with("letter_"))
        .collect();
    let read = |mut line: Vec<&Placement>, along: &dyn Fn(Vec3) -> f64| -> String {
        line.sort_by(|a, b| along(foot(a)).total_cmp(&along(foot(b))));
        line.iter().map(|p| &p.part["letter_".len()..]).collect()
    };
    let fore = |p: &&Placement| foot(p).x > 0.0;
    let bow = |side: f64| {
        let on = letters
            .iter()
            .filter(fore)
            .filter(|p| foot(p).z * side > 0.0);
        read(on.collect(), &|at| at.x * side)
    };
    assert_eq!([bow(1.0), bow(-1.0)], ["titanic", "titanic"]);
    let aft: Vec<&Placement> = letters.iter().filter(|p| !fore(p)).collect();
    let middle = aft.iter().map(|p| foot(p).y).sum::<f64>() / aft.len() as f64;
    let line = |over: bool| {
        let on = aft.iter().copied().filter(|p| (foot(p).y > middle) == over);
        read(on.collect(), &|at| at.z)
    };
    assert_eq!([line(true), line(false)], ["titanic", "liverpool"]);
    for letter in &letters {
        let at = foot(letter);
        assert!(letter.place.determinant() > 0.0, "{} mirrored", letter.part);
        let out = axes::to_sim(letter.place.y_axis.truncate().normalize());
        if at.x > 0.0 {
            let side = shape.breadth(at.x, at.y, at.z.signum() as i32);
            assert!(
                (at.z.abs() - side).abs() < 0.05,
                "{} at {at:?}",
                letter.part
            );
            assert!(out.z * at.z > 0.0, "{} faces in", letter.part);
        } else {
            assert!(out.x < 0.0, "{} faces forward", letter.part);
        }
    }
}

#[test]
fn her_funnels_stays_go_with_their_funnels() {
    let layout = her();
    let rules = BrawlRules::load_default(&common::data_root()).expect("the rules");
    let stacks = spars::stacks(&layout);
    assert_eq!(stacks.len(), 4);
    let mut stays = [0; 4];
    for line in rig::lines(&layout, &rules) {
        if line.kind != "funnel stay" {
            continue;
        }
        let fast = line.made_fast(&stacks).expect("a wire made fast");
        stays[fast.funnel.expect("her funnel") as usize] += 1;
    }
    assert_eq!(stays, [12; 4], "six a side to each");
}

#[test]
fn her_masts_and_funnels_lean_aft() {
    let layout = her();
    let funnels = layout
        .blockers
        .iter()
        .filter_map(|b| spars::funnel(&layout, b));
    let funnels: Vec<_> = funnels.collect();
    assert_eq!(funnels.len(), 4);
    for funnel in &funnels {
        assert!(funnel.axis.at(funnel.top).x < funnel.axis.foot.x - 2.0);
        assert!(funnel.long > funnel.wide * 1.2, "an oval");
        assert!((18.0..24.0).contains(&(funnel.top - funnel.axis.foot.y)));
    }
    let masts = spars::masts(&layout);
    assert_eq!(masts.len(), 2);
    for mast in &masts {
        assert!(mast.axis.at(mast.truck).x < mast.axis.foot.x - 4.0);
        assert!(mast.thick(mast.truck) < 0.4 * mast.thick(mast.axis.foot.y));
    }
}

#[test]
fn each_hole_in_her_screens_holds_one_window() {
    let layout = her();
    let windows = screens::windows(&layout);
    let screen = &traced_lights::of(&layout).expect("her lights").screen;
    let on = |wall: &str| windows.iter().filter(|w| w.wall == wall).count();
    assert_eq!(on(screens::PROMENADE), 2 * screen.len(), "either side");
    assert_eq!(
        (on(screens::BRIDGE_FRONT), on(screens::BRIDGE_SIDE)),
        (9, 2)
    );
    let placed = titanic_fittings::placements(&layout);
    let hung = [
        titanic_fittings::SCREEN_WINDOW,
        titanic_fittings::BRIDGE_WINDOW,
    ];
    let hung = placed.iter().filter(|(part, _)| hung.contains(part));
    assert_eq!(hung.count(), windows.len());
}

#[test]
fn her_rails_run_on_from_one_another() {
    let layout = her();
    let paths = RailPaths::of(&layout);
    let mut met = 0;
    for (index, railing) in layout.railings.iter().enumerate() {
        for (other, next) in layout.railings.iter().enumerate().skip(index + 1) {
            if next.platform != railing.platform || next.from != railing.to {
                continue;
            }
            let (path, on) = (paths.path(index), paths.path(other));
            let apart = path[path.len() - 1].distance_to(on[0]);
            assert!(apart < 1e-6, "rails {index} and {other} {apart} m apart");
            met += 1;
        }
    }
    assert!(met > 50, "{met}");
}

#[test]
fn her_poops_rail_is_one_curve_with_its_posts_evenly_along_it() {
    let layout = her();
    let eased = RailPaths::of(&layout).eased(|_| true);
    let after = |index: &usize| {
        let railing = &layout.railings[*index];
        let deck = layout.platforms[railing.platform as usize].height;
        railing.from.x.min(railing.to.x) < -120.0 && (3.0..3.6).contains(&deck)
    };
    let spans: Vec<usize> = (0..eased.len()).filter(after).collect();
    let line = |span: usize| eased[span].as_ref().expect("an open rail");
    let ends = |span: usize| [line(span).points[0], *line(span).points.last().unwrap()];
    let turned = |a: Vec2, b: Vec2, c: Vec2| ((b - a).angle_to(c - b)).abs();
    let (mut joints, mut posts, mut length) = (0, 0, 0.0);
    for &span in &spans {
        let points = &line(span).points;
        for run in points.windows(3) {
            let kink = turned(run[0], run[1], run[2]);
            assert!(kink < 0.2, "a kink of {kink} in rail {span}");
        }
        for (end, at) in ends(span).into_iter().enumerate() {
            let inner = points[if end == 0 { 1 } else { points.len() - 2 }];
            for &other in spans.iter().filter(|&&other| other > span) {
                for theirs in (0..2).filter(|&theirs| ends(other)[theirs].distance_to(at) < 1e-6) {
                    let on = &line(other).points;
                    let next = on[if theirs == 0 { 1 } else { on.len() - 2 }];
                    let kink = turned(inner, at, next);
                    assert!(kink < 0.2, "a kink of {kink} from {span} to {other}");
                    joints += 1;
                }
            }
        }
        posts += line(span).posts.len();
        length += points
            .windows(2)
            .map(|run| run[0].distance_to(run[1]))
            .sum::<f64>();
    }
    assert_eq!(joints, spans.len() - 1, "one line round her stern");
    let apart = length / posts as f64;
    assert!((1.4..1.6).contains(&apart), "a post every {apart} m");
}

#[test]
fn beams_run_over_her_open_promenades_only() {
    let layout = her();
    let indoors = ship_drawing::indoors(&layout).expect("her cells");
    let beams = open_beams::of(&layout, &*indoors, None);
    assert!(beams.len() > 150, "{}", beams.len());
    for beam in &beams {
        let middle = beam.area.get_center();
        let under = axes::point_of(middle.x, beam.bottom - 0.3, middle.y);
        assert!(!indoors(under), "a beam in a room at {middle:?}");
        assert!((beam.top - beam.bottom - open_beams::DEEP).abs() < 1e-9);
    }
}

/// Her builders' lines are finer aft than her rooms once were.
#[test]
fn nothing_of_her_stands_out_through_her_counter() {
    let layout = her();
    let shape = HullShape::of(&layout);
    for room in &layout.rooms {
        let (x, y) = (room.area.position.x, room.floor_height + 0.5);
        if x > HER_COUNTER || y > 3.0 {
            continue;
        }
        for z in [room.area.position.y, room.area.end().y] {
            let side = shape.breadth(x, y, if z > 0.0 { 1 } else { -1 });
            assert!(z.abs() < side + 0.35, "{} at {x}: {z} of {side}", room.name);
        }
    }
    let body = ship_drawing::body_builder(&layout, &bodywork::threads);
    let mut asked = 0;
    for corner in body.to_mesh().0 {
        let at = axes::to_sim(corner.pos.into());
        if at.x > HER_COUNTER || !(-2.0..2.9).contains(&at.y) {
            continue;
        }
        let side = shape.breadth(at.x, at.y, if at.z > 0.0 { 1 } else { -1 });
        if !side.is_nan() {
            assert!(at.z.abs() < side + 0.06, "{at:?} out of her side {side}");
            asked += 1;
        }
    }
    assert!(asked > 10_000, "{asked}");
}
