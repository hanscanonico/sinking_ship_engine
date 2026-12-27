//! Her rigging and a barque's, held to her data and rules.

use crate::common;
use drawing::part_kit::EveryPart;
use drawing::rig_line::{self, Line, LineKind};
use drawing::{masts, sorting};

use drawing::fittings::Fittings;
use drawing::hull_shape::HullShape;
use drawing::stern_gear::SternGear;
use drawing::{rig_fittings as rig, sail_rig};
use glam::Vec3 as GVec3;
use sim::brawl_rules::BrawlRules;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::OnceLock;

fn rules() -> &'static BrawlRules {
    static RULES: OnceLock<BrawlRules> = OnceLock::new();
    RULES.get_or_init(|| BrawlRules::load_default(&common::data_root()).expect("the rules"))
}

fn count(lines: &[Line], kind: LineKind) -> usize {
    lines.iter().filter(|line| line.kind == kind).count()
}

#[test]
fn every_line_clears_a_body_and_her_masts_are_rigged() {
    for (ship, derricks) in [
        ("steamer", 1),
        ("trawler", 1),
        ("barque", 0),
        ("tug", 0),
        ("titanic", 1),
    ] {
        let layout = common::ship(ship);
        let rules = rules();
        let lines = rig::lines(&layout, rules);
        println!(
            "{ship}: {} halyard lines, {} stays, {} aerial wires, {} derricks",
            count(&lines, LineKind::Halyard),
            count(&lines, LineKind::Stay),
            count(&lines, LineKind::Aerial),
            count(&lines, LineKind::Boom)
        );
        for line in &lines {
            if line.kind != LineKind::Gooseneck {
                assert!(
                    rig_line::clears(&layout, rules, line),
                    "{ship}: a {:?} from {} in a body's way",
                    line.kind,
                    line.from
                );
            }
        }

        let masts = layout
            .blockers
            .iter()
            .filter(|blocker| masts::is_mast(&layout, blocker))
            .count();
        assert!(
            count(&lines, LineKind::Halyard) <= 4 * masts,
            "{ship}: halyards"
        );
        if masts > 0 {
            assert!(
                count(&lines, LineKind::Halyard) + count(&lines, LineKind::Stay) > 0,
                "{ship}: a mast with nothing rigged to it"
            );
        }

        assert_eq!(count(&lines, LineKind::Boom), derricks, "{ship}: derricks");
    }
}

#[test]
fn a_lines_part_is_drawn_from_its_one_end_to_the_other() {
    let line = Line::new(
        Vec3::new(1.0, 5.0, 2.0),
        Vec3::new(4.0, 9.0, -1.0),
        0.04,
        rig_line::WIRE,
    );
    let place = rig_line::place(&line);
    let from = place.transform_point3(GVec3::ZERO);
    let to = place.transform_point3(GVec3::X);
    assert!(from.distance(drawing::axes::point(line.from)) < 1e-4);
    assert!(to.distance(drawing::axes::point(line.to)) < 1e-4);

    // The model's line is LINE_MADE thick.
    let across = place.transform_vector3(GVec3::Y);
    assert!((across.length() - (0.04 / rig_line::LINE_MADE) as f32).abs() < 1e-4);
    assert!(across.dot(to - from).abs() < 1e-4);

    assert!(place.determinant() > 0.0, "a line drawn mirrored");
}

#[test]
fn only_the_barque_goes_under_sail() {
    for (ship, sail) in [
        ("barque", true),
        ("steamer", false),
        ("trawler", false),
        ("tug", false),
        ("ferry", false),
        ("freighter", false),
        ("titanic", false),
    ] {
        assert_eq!(masts::under_sail(&common::load_ship(ship)), sail, "{ship}");
    }
}

#[test]
fn the_barque_is_rigged_as_one() {
    let layout = common::ship("barque");
    let rules = rules();
    let lines = rig::lines(&layout, rules);
    let masts = masts::masts(&layout).len();
    assert_eq!(masts, 3);
    for line in &lines {
        assert!(
            rig_line::clears(&layout, rules, line),
            "a {:?} from {} in a body's way",
            line.kind,
            line.from
        );
    }

    assert_eq!(
        count(&lines, LineKind::Yard),
        2 * sail_rig::YARDS_AT.len(),
        "a yard missing"
    );
    assert_eq!(count(&lines, LineKind::SpankerBoom), 1);
    assert_eq!(count(&lines, LineKind::Gaff), 1);
    assert_eq!(count(&lines, LineKind::Bowsprit), 1);
    assert_eq!(count(&lines, LineKind::JibBoom), 1);
    assert_eq!(
        count(&lines, LineKind::Shroud),
        2 * sail_rig::SHROUDS * masts,
        "a shroud that does not clear a body"
    );
    assert_eq!(count(&lines, LineKind::Backstay), 4 * masts);
    assert_eq!(
        count(&lines, LineKind::Deadeyes),
        count(&lines, LineKind::Shroud) + count(&lines, LineKind::Backstay)
    );
    assert!(count(&lines, LineKind::Ratline) > 20 * masts);
    assert!(count(&lines, LineKind::Stay) >= 4 * (masts - 1));
    assert_eq!(count(&lines, LineKind::Boom), 0, "a steamer's derrick");
    assert_eq!(
        count(&lines, LineKind::Halyard),
        0,
        "a steamer's signal halyards"
    );

    // Her yards are square across her.
    for yard in lines.iter().filter(|line| line.kind == LineKind::Yard) {
        assert!((yard.from.x - yard.to.x).abs() < 1e-9);
        assert!((yard.from.y - yard.to.y).abs() < 1e-9);
    }

    let shape = HullShape::of(&layout);
    assert_eq!(
        SternGear::of(&layout, Some(&shape))
            .expect("her stern gear")
            .screw,
        0.0
    );
}

#[test]
fn her_spanker_boom_is_low_and_her_bowsprit_clears_her_rail() {
    let layout = common::ship("barque");
    let rules = rules();
    let lines = rig::lines(&layout, rules);

    // A body's height and jump over the deck under it: a deckhouse roof is no reason to cock it.
    let boom = lines
        .iter()
        .find(|line| line.kind == LineKind::SpankerBoom)
        .expect("a spanker boom");
    let gaff = lines
        .iter()
        .find(|line| line.kind == LineKind::Gaff)
        .expect("a gaff");
    let mut poop = f64::NEG_INFINITY;
    for platform in &layout.platforms {
        let mut along = 0.0;
        while along <= 1.0 {
            let under = boom.from.lerp(boom.to, along);
            if platform.height < under.y && platform.area.has_point(Vec2::new(under.x, under.z)) {
                poop = poop.max(platform.height);
            }
            along += 0.05;
        }
    }

    assert!(
        boom.from.y - poop < rules.body_height + rules.jump_height + 1.5,
        "the boom's heel half up her mizzen"
    );
    assert!(gaff.from.y > boom.from.y + 2.0);
    let peak = (gaff.to.y - gaff.from.y)
        .atan2((gaff.to.x - gaff.from.x).abs())
        .to_degrees();
    assert!((15.0..=45.0).contains(&peak), "the gaff's peak {peak}");

    let bowsprit = lines
        .iter()
        .find(|line| line.kind == LineKind::Bowsprit)
        .expect("a bowsprit");
    let mut deck = f64::NEG_INFINITY;
    for platform in &layout.platforms {
        if platform
            .area
            .has_point(Vec2::new(bowsprit.from.x - 0.5, 0.0))
        {
            deck = deck.max(platform.height);
        }
    }

    assert!(
        bowsprit.from.y - (sail_rig::BOWSPRIT_THICK * 0.5) > deck + rules.railing_height,
        "the bowsprit through her rail"
    );
}

#[test]
fn a_yard_stands_upright_along_its_line() {
    let line = Line::new(
        Vec3::new(2.0, 12.0, -8.0),
        Vec3::new(2.0, 12.0, 8.0),
        0.24,
        rig_line::YARD,
    );
    let place = rig_line::place(&line);
    assert!(
        place
            .transform_point3(GVec3::ZERO)
            .distance(drawing::axes::point(line.from))
            < 1e-4
    );
    assert!(
        place
            .transform_point3(GVec3::X)
            .distance(drawing::axes::point(line.to))
            < 1e-4
    );

    let up = place.transform_vector3(GVec3::Y);
    assert!(up.angle_between(GVec3::Y).to_degrees() < 1e-3);
    assert!((up.length() - (0.24 / rig_line::YARD_MADE) as f32).abs() < 1e-4);
}

#[test]
fn she_is_rigged_by_the_rules_her_fittings_are_told() {
    for ship in ["steamer", "barque"] {
        let layout = common::ship(ship);
        let kit = EveryPart;
        let mut told = Fittings::new(&kit, &layout, sorting::indoors(&layout)).with_rules(rules());
        told.family = "RigFittings";
        rig::dress_by_rules(&mut told);
        let mut untold = Fittings::new(&kit, &layout, sorting::indoors(&layout));
        rig::dress_by_rules(&mut untold);
        assert!(told.placements.len() > 5, "{ship} rigged");
        assert!(untold.placements.is_empty(), "{ship} rigged by no rules");
        for placement in &told.placements {
            assert!(!placement.inside, "{ship}: rigging out of doors");
            assert!(placement.place.is_finite());
        }
    }
}

#[test]
fn a_slack_line_hangs_in_pieces_along_its_curve() {
    let mut line = Line::new(
        Vec3::new(0.0, 30.0, 0.0),
        Vec3::new(60.0, 32.0, 1.0),
        0.02,
        rig_line::WIRE,
    );
    line.sag = rig_line::hang(line.from, line.to, rig_line::AERIAL_SLACK);
    assert!((line.sag - (rig_line::AERIAL_SLACK * 3601.0f64.sqrt())).abs() < 1e-9);
    let middle = line.at(0.5);
    assert!((middle.y - (31.0 - line.sag)).abs() < 1e-9);
    assert!((middle.x - 30.0).abs() < 1e-9 && (middle.z - 0.5).abs() < 1e-9);

    let places = rig_line::places(&line);
    let count = rig_line::pieces(&line);
    assert_eq!(places.len(), count);
    assert!(count > 1 && count <= rig_line::MOST_PIECES);
    let point = |share: f64| drawing::axes::point(line.at(share));
    for (index, place) in places.iter().enumerate() {
        let from = place.transform_point3(GVec3::ZERO);
        let to = place.transform_point3(GVec3::X);
        let (a, b) = (
            index as f64 / count as f64,
            (index + 1) as f64 / count as f64,
        );
        assert!(
            from.distance(point(a)) < 1e-4,
            "piece {index} starts on the curve"
        );
        assert!(
            to.distance(point(b)) < 1e-4,
            "piece {index} ends on the curve"
        );
        let off = ((from + to) * 0.5).distance(point((a + b) * 0.5));
        assert!(
            off <= rig_line::SAG_KEPT as f32 + 1e-4,
            "piece {index} {off} m off"
        );
    }

    line.sag = rig_line::SAG_KEPT * 0.5;
    assert_eq!(rig_line::places(&line).len(), 1, "a line hanging so little");
    line.sag = 3.0;
    line.part = rig_line::BOOM;
    assert_eq!(rig_line::places(&line).len(), 1, "a spar");
}

/// Each line no slacker than its kind (`rig_line::slack`, `sail_rig::slack`), clear of a body.
#[test]
fn her_aerial_hangs_slack_and_her_stays_taut() {
    let span = |line: &Line| {
        let (x, z) = (line.to.x - line.from.x, line.to.z - line.from.z);
        ((x * x) + (z * z)).sqrt()
    };
    for ship in ["titanic", "steamer", "barque"] {
        let layout = common::ship(ship);
        let lines = rig::lines(&layout, rules());
        for line in &lines {
            let slack = if ship == "barque" {
                sail_rig::slack(line.kind)
            } else {
                rig_line::slack(line.kind)
            };
            assert!(line.sag >= 0.0 && line.sag <= (slack * span(line)) + 1e-9);
            match line.kind {
                LineKind::Runner
                | LineKind::Shroud
                | LineKind::Ratline
                | LineKind::Futtock
                | LineKind::Chain
                | LineKind::Spreader => {
                    assert_eq!(line.sag, 0.0, "{ship}: a {:?} hangs straight", line.kind);
                }
                LineKind::Stay => assert!(line.sag <= (span(line) * rig_line::TAUT) + 1e-9),
                _ => {}
            }
        }
        for line in lines.iter().filter(|line| line.kind == LineKind::Aerial) {
            println!(
                "{ship}: an aerial wire over {:.1} m hangs {:.2} m in {} pieces",
                span(line),
                line.sag,
                rig_line::pieces(line)
            );
            assert!(
                line.sag > span(line) * rig_line::TAUT * 2.0,
                "{ship}: a slack aerial"
            );
            assert!(rig_line::pieces(line) > 2);
        }
        for line in lines.iter().filter(|line| line.kind == LineKind::Stay) {
            println!(
                "{ship}: a stay over {:.1} m hangs {:.2} m in {} pieces",
                span(line),
                line.sag,
                rig_line::pieces(line)
            );
        }
    }
    let aerials = rig::lines(&common::ship("titanic"), rules())
        .into_iter()
        .filter(|line| line.kind == LineKind::Aerial)
        .count();
    let to_masts = 2;
    assert_eq!(aerials, rig_line::AERIAL_WIRES.len() + to_masts);
}
