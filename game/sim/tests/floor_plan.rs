//! Her decks' plans (FloorPlans, ADR 0082) say of a square only what Surfaces says of it: over
//! every square of every deck of every ship of the data, as a match first stands her and as a
//! late pose leaves her — decks gone, railings failed, funnels down, doors shut.

use crate::common;

use std::sync::Arc;

use common::deck;
use sim::ai::floor_plan::{FloorPlan, FloorPlans, PlanBody};
use sim::ai::BotFloorWay;
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::{ShipOpening, ShipStructure};
use sim::surfaces::ObstacleBody;
use sim::{
    BrawlRules, FunnelFall, PropState, ShipLayout, ShipPose, SimMath, Surfaces, Transform3D, Vec2,
    Vec3,
};

/// The fleet's two liners: each a test of her own, for the size of her.
const LINERS: [&str; 2] = ["small_titanic", "titanic"];

/// Every ship of the data's fleet, the test-only ones too.
fn ships() -> Vec<String> {
    let folder = common::data_root().join("ships");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .expect("the data's ships")
        .map(|entry| entry.expect("a ship").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The body BotFloorWay's squares are asked for.
fn body(rules: &BrawlRules) -> PlanBody {
    PlanBody {
        radius: rules.body_radius * BotFloorWay::SNUG,
        step: rules.step_height,
        body_height: rules.body_height,
        crawl_height: rules.crawl_height,
    }
}

/// BotFloorWay's Stands, asked of Surfaces alone, of a body keeping to no stair: on a deck — on
/// a stair's own surface a plan never answers — with no obstacle and no railing holding it.
fn stands(surfaces: &Surfaces, rules: &BrawlRules, point: Vec3) -> bool {
    let surface = surfaces.under(point, rules.step_height, Surfaces::NONE);
    if surface == Surfaces::NONE || surfaces.is_ramp(surface) {
        return false;
    }

    let radius = rules.body_radius * BotFloorWay::SNUG;
    let feet = Vec3::new(point.x, surfaces.height_at(surface, point), point.z);
    let held = surfaces.any_obstacle(&ObstacleBody {
        ship_point: feet,
        radius,
        body_height: rules.body_height,
        step: rules.step_height,
        except_prop: Surfaces::NONE,
        crawl_height: rules.crawl_height,
        crawl_reach: -1.0,
        there: false,
    });
    !held
        && !surfaces.any_rail(
            feet,
            radius,
            surface,
            rules.step_height,
            rules.railing_height,
        )
}

/// What the sweep of a ship counted: the squares her plans answered, those of them a body
/// stands on, and — where every square was asked of Surfaces too — all a body stands on.
#[derive(Default)]
struct Swept {
    answered: i64,
    standing: i64,
    stood: i64,
}

/// Every square of every deck of hers, of Cell's side and of Finer's, with the feet level with
/// the deck, a step over it and a step under: where her plans answer, Surfaces says the same.
/// `all`: Surfaces is asked of the squares no plan answers too, to count where a body stands.
fn sweep(layout: &ShipLayout, surfaces: &Surfaces, rules: &BrawlRules, all: bool) -> Swept {
    let mut swept = Swept::default();
    let step = rules.step_height;
    for (fine, side) in [
        (false, BotFloorWay::CELL),
        (true, BotFloorWay::CELL * BotFloorWay::FINER),
    ] {
        let mut plans = FloorPlans::new(body(rules));
        plans.begin(surfaces);
        for (platform, deck) in layout.platforms.iter().enumerate() {
            plans.stood_on(surfaces, platform as i32);
            let end = deck.area.end();
            let columns = SimMath::floor_to_int(deck.area.position.x / side) - 1
                ..=SimMath::floor_to_int(end.x / side) + 1;
            let rows = SimMath::floor_to_int(deck.area.position.y / side) - 1
                ..=SimMath::floor_to_int(end.y / side) + 1;
            for row in rows {
                for column in columns.clone() {
                    for feet in [deck.height, deck.height + step, deck.height - step] {
                        let point = Vec3::new(
                            FloorPlan::middle(column, side),
                            feet,
                            FloorPlan::middle(row, side),
                        );
                        let answer = plans.stands(surfaces, fine, side, (column, row), feet);
                        if answer.is_none() && !all {
                            continue;
                        }

                        let plainly = stands(surfaces, rules, point);
                        swept.stood += i64::from(plainly);
                        let Some(answer) = answer else {
                            continue;
                        };

                        swept.answered += 1;
                        swept.standing += i64::from(answer);
                        assert_eq!(
                            answer, plainly,
                            "{}: deck {platform} ({}), a square of {side} m at {point:?}",
                            layout.resource_name, deck.name
                        );
                    }
                }
            }
        }
    }

    swept
}

/// A ship as a match first stands her: her crates where they start, nothing gone.
fn whole(name: &str) -> (Arc<ShipLayout>, Surfaces) {
    let layout = Arc::new(deck::layout(name));
    let pose = Arc::new(ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY));
    let mut surfaces = deck::surfaces(&layout);
    surfaces.honour(
        &pose,
        Some(&[]),
        Some(&PropState::from_layout(&layout)),
        false,
    );
    (layout, surfaces)
}

/// A ship as a late pose leaves her: every third deck by name collapsed, a railing in three
/// failed and one in five broken by the match, her funnels down toward her bow, every door
/// shut — the odd ones half way — and her crates where they started.
fn wrecked(name: &str) -> (Arc<ShipLayout>, Surfaces) {
    let layout = Arc::new(deck::layout(name));
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    let mut decks: Vec<&String> = Vec::new();
    for platform in &layout.platforms {
        if !decks.contains(&&platform.name) {
            decks.push(&platform.name);
        }
    }

    pose.collapsed = decks
        .iter()
        .skip(2)
        .step_by(3)
        .map(|&name| name.clone())
        .collect();

    pose.broken_railings = (0..layout.railings.len() as i32).step_by(3).collect();
    let broken: Vec<i32> = (1..layout.railings.len() as i32).step_by(5).collect();
    if let Some(structure) = &layout.structure {
        for fitting in &structure.fittings {
            if fitting.kind == FittingKind::Funnel {
                pose.felled
                    .push(FunnelFall::new(fitting, Vec2::new(1.0, 0.0), 0, 30, 60));
            }
        }

        let doors = structure.openings.iter().filter(|door| door.shuts_at_hit);
        for (index, door) in doors.enumerate() {
            let shut = if index % 2 == 1 { 0.5 } else { 1.0 };
            pose.doors_shut.insert(door.name.clone(), shut);
        }
    }

    pose.falls = pose.felled.clone();
    let mut surfaces = deck::surfaces(&layout);
    surfaces.honour(
        &Arc::new(pose),
        Some(&broken),
        Some(&PropState::from_layout(&layout)),
        false,
    );
    (layout, surfaces)
}

#[test]
fn a_plan_answers_as_surfaces_over_every_square_of_the_smaller_ships() {
    let rules = deck::rules();
    for name in ships() {
        if LINERS.contains(&name.as_str()) {
            continue;
        }

        let (layout, surfaces) = whole(&name);
        let swept = sweep(&layout, &surfaces, &rules, true);

        // Not for nothing: the plans answer for most of where a body stands on her decks.
        assert!(
            swept.standing * 10 >= swept.stood * 7,
            "{name}: her plans answered {} of the {} squares a body stands on",
            swept.standing,
            swept.stood
        );
    }
}

#[test]
fn a_plan_answers_as_surfaces_over_every_square_of_the_small_titanic() {
    let (layout, surfaces) = whole("small_titanic");
    let swept = sweep(&layout, &surfaces, &deck::rules(), false);
    assert!(swept.standing > 0, "her plans answered nowhere");
}

#[test]
fn a_plan_answers_as_surfaces_over_every_square_of_the_titanic() {
    let (layout, surfaces) = whole("titanic");
    let swept = sweep(&layout, &surfaces, &deck::rules(), false);
    assert!(swept.standing > 0, "her plans answered nowhere");
}

#[test]
fn a_plan_answers_as_surfaces_of_a_ship_wrecked() {
    let rules = deck::rules();
    for name in ships() {
        if name == "titanic" {
            continue;
        }

        let (layout, surfaces) = wrecked(&name);
        let swept = sweep(&layout, &surfaces, &rules, false);
        assert!(swept.answered > 0, "{name}: her plans answered nowhere");
    }
}

/// The flat deck with two doors standing alone on it, no wall round them: one across her
/// length, one along it, each a metre wide and two high.
fn doored() -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    let door = |name: &str, centre: Vec3, size: Vec3| ShipOpening {
        name: name.to_string(),
        centre,
        size,
        shuts_at_hit: true,
        ..Default::default()
    };
    let mut structure = ShipStructure::default();
    structure.openings = vec![
        door(
            "across",
            Vec3::new(-6.1, 1.0, 0.3),
            Vec3::new(0.0, 2.0, 1.0),
        ),
        door("along", Vec3::new(4.3, 1.0, -1.2), Vec3::new(1.0, 2.0, 0.0)),
    ];
    layout.structure = Some(Arc::new(structure));
    layout
}

/// Her doors open, shutting and shut hold a body only in their doorways, which a plan leaves to
/// Surfaces; a leaf further out than its doorway — as no sinking has one — is asked at each
/// square.
#[test]
fn a_plan_answers_as_surfaces_round_a_doors_leaf_wherever_it_stands() {
    let rules = deck::rules();
    let layout = Arc::new(doored());
    for shut in [0.0, 0.5, 1.0, 3.0] {
        let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
        pose.doors_shut.insert("across".to_string(), shut);
        pose.doors_shut.insert("along".to_string(), shut);
        let mut surfaces = deck::surfaces(&layout);
        surfaces.honour(&Arc::new(pose), None, None, false);
        let swept = sweep(&layout, &surfaces, &rules, true);
        assert!(
            swept.standing * 10 >= swept.stood * 7,
            "shut {shut}: her plans answered {} of the {} squares a body stands on",
            swept.standing,
            swept.stood
        );
    }
}

/// Crates stood all over her decks, where no layout stands them: on a square's middle, between
/// squares, at a deck's edge, one on another, a low one beside a higher.
#[test]
fn a_plan_answers_as_surfaces_among_crates_stood_anywhere() {
    let rules = deck::rules();
    for name in ships() {
        if LINERS.contains(&name.as_str()) {
            continue;
        }

        let mut layout = deck::layout(&name);
        let mut crates = Vec::new();
        for platform in &layout.platforms {
            let area = platform.area;
            for (across, down) in [(0.5, 0.5), (0.26, 0.31), (0.0, 0.77), (0.81, 1.0)] {
                let at = area.position + Vec2::new(area.size.x * across, area.size.y * down);
                let stood = deck::crate_at(Vec3::new(at.x, platform.height, at.y).held());
                let lid = stood.pos.y + stood.height;
                crates.push(stood);
                if across == 0.5 {
                    crates.push(deck::crate_at(Vec3::new(at.x + 0.1, lid, at.y).held()));
                }

                // A low one a body steps onto, and beside it one too high to step onto from
                // the deck, not from the low one's lid.
                if across == 0.26 {
                    let mut low = deck::crate_at(Vec3::new(at.x + 1.3, platform.height, at.y));
                    low.height = rules.step_height - 0.05;
                    let mut beside = low.clone();
                    beside.pos.x += 0.6;
                    beside.height = rules.step_height + 0.15;
                    crates.extend([low, beside]);
                }
            }
        }

        layout.props = crates;
        let layout = Arc::new(layout);
        let pose = Arc::new(ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY));
        let mut surfaces = deck::surfaces(&layout);
        surfaces.honour(&pose, None, Some(&PropState::from_layout(&layout)), false);
        let swept = sweep(&layout, &surfaces, &rules, false);
        assert!(swept.answered > 0, "{name}: her plans answered nowhere");
    }
}
