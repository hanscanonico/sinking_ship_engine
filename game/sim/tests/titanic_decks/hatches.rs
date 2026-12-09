//! TitanicHatchesTests (from the Godot tests/unit/core/test_titanic_hatches.gd): her forward
//! cargo hatches shut where her plates draw them (#399): shut covers of loose boards (#503), No.
//! 1 trunked from G deck up to its cover (#513), and the Britannic's 'tweens keeping their ports.

use std::sync::{Arc, OnceLock};

use crate::box_barge::{held2, BoxBarge};
use crate::common::{flooding, sinking};
use sim::shared::Shared;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart};
use sim::sinking::sink_timeline::EventKind;
use sim::sinking::{HitDamage, SeaPhysics, ShipOpening, ShipStructure, SinkBake, SinkStepper};
use sim::{Vec2, Vec3};

/// The most a casing's face weeps through its seams, in m² (tools/titanic_leakage.py).
const SEAMS: f64 = 0.05;
const G_DECK: f64 = -11.0;

/// The pieces her trunks part a 'tween into, by the 'tween's name (gen_titanic.py's part_round).
const PIECES: [&str; 4] = ["port", "starboard", "aft", "fore"];

/// Her hatch boards' thickness, in metres (3 in, est.): the head that lifts them off.
const LIFT_HEAD: f64 = 0.0762;
const COLLAPSE_HEAD: f64 = 1.0;
const LEAK_AREA: f64 = 0.05;

/// The test tanks' floor, and the head across a cover in them: over its lift, under its collapse.
const TANK_FLOOR: f64 = -20.0;
const SMALL_HEAD: f64 = 0.5;
const AIR_PIPE: f64 = 0.008;

const COVERS: [(&str, [&str; 2]); 4] = [
    ("cover_no_1_hatch_port", ["no_1_hatch_trunk", "hold_1_d"]),
    (
        "cover_no_1_hatch_starboard",
        ["no_1_hatch_trunk", "hold_1_d"],
    ),
    ("cover_no_2_hatch", ["hold_2_tween", "d_deck_forward"]),
    // (No. 3's 'tween runs aft under her flat D deck: the space under her stepped D deck over it.)
    ("cover_bunker_hatch", ["hold_3_upper", "d_deck_forward"]),
];

/// Each trunk, the hold under it.
const TRUNKS: [(&str, &str); 1] = [("no_1_hatch_trunk", "hold_1")];

/// The open hatchways her generator once laid there (est.).
const HATCHWAYS: [&str; 4] = [
    "stair_hold_1_tween",
    "stair_hold_2_tween",
    "stair_hold_1_d",
    "stair_hold_1",
];

fn structure() -> &'static ShipStructure {
    static TITANIC: OnceLock<ShipStructure> = OnceLock::new();
    TITANIC.get_or_init(|| flooding::structure("titanic"))
}

/// Flooding.Opening: an opening of a structure by its name.
fn opening<'a>(structure: &'a ShipStructure, name: &str) -> Option<&'a ShipOpening> {
    structure
        .openings
        .iter()
        .find(|opening| opening.name == name)
}

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= by,
        "{what}: {actual}, not {expected} within {by}"
    );
}

#[test]
fn each_forward_hatch_is_a_shut_cover_of_loose_boards() {
    let structure = structure();
    for (cover_name, joins) in COVERS {
        let cover = opening(structure, cover_name);
        assert!(cover.is_some(), "{cover_name} laid");
        let Some(cover) = cover else { continue };
        assert_eq!(cover.joins, joins, "{cover_name}'s cells");
        assert_eq!(cover.kind, OpeningKind::Hatch, "{cover_name} a hatch");
        assert_eq!(cover.starts, OpeningStart::Shut, "{cover_name} shut");
        within(
            cover.leak_head,
            LIFT_HEAD,
            1e-6,
            &format!("{cover_name} lifts at 3 in"),
        );
        assert_eq!(
            cover.opens_toward, cover.joins[1],
            "{cover_name} floats off upward"
        );
        let under = structure.cell_named(&cover.joins[0]);
        let over = structure.cell_named(&cover.joins[1]);
        if under != -1 && over != -1 {
            within(
                structure.cells[over as usize].low.y,
                structure.cells[under as usize].high.y,
                0.01,
                &format!(
                    "{cover_name}: {} the space over {}",
                    cover.joins[1], cover.joins[0]
                ),
            );
        }

        within(
            cover.collapse_head,
            COLLAPSE_HEAD,
            1e-6,
            &format!("{cover_name} gives way at 1 m"),
        );
        within(
            cover.leak_area,
            LEAK_AREA,
            1e-6,
            &format!("{cover_name} weeps 0.05 m²"),
        );
        let pipe = opening(structure, &format!("pipe_{cover_name}"));
        assert!(pipe.is_some(), "{cover_name}'s air pipe");
        if let Some(pipe) = pipe {
            assert_eq!(
                pipe.joins, cover.joins,
                "{cover_name}'s air pipe between its cells"
            );
            within(
                pipe.flow_area(),
                AIR_PIPE,
                1e-6,
                &format!("{cover_name}'s 100 mm pipe"),
            );
        }
    }
}

#[test]
fn no_open_hatchway_stands_where_her_plates_draw_a_cover() {
    let structure = structure();
    for hatchway in HATCHWAYS {
        assert!(
            opening(structure, hatchway).is_none(),
            "{hatchway}, open where her plates draw a cover"
        );
    }

    for opening in &structure.openings {
        let into_trunk = opening.joins.iter().any(|cell| cell == "hold_1_d")
            && opening.joins.iter().any(|cell| cell == "forecastle");
        assert!(
            !into_trunk,
            "{}, a way into No. 1's enclosed trunk",
            opening.name
        );
    }
}

#[test]
fn each_forward_hatch_is_trunked_from_its_hold_up_to_its_cover() {
    let structure = structure();
    for (trunk_name, hold) in TRUNKS {
        let index = structure.cell_named(trunk_name);
        assert_ne!(index, -1, "{trunk_name} laid");
        within(
            structure.cells[index as usize].low.y,
            G_DECK,
            1e-4,
            &format!("{trunk_name} on G deck"),
        );
        let mut hatchways = 0;
        let mut covers: Vec<&str> = Vec::new();
        for opening in &structure.openings {
            if !opening.joins.iter().any(|cell| cell == trunk_name) {
                continue;
            }

            let cover = opening.name.strip_prefix("pipe_").unwrap_or(&opening.name);
            if opening.joins.iter().any(|cell| cell == hold) {
                hatchways += 1;
                assert_eq!(
                    opening.starts,
                    OpeningStart::Open,
                    "{trunk_name} open to its hold"
                );
                within(
                    opening.centre.y,
                    G_DECK,
                    1e-4,
                    &format!("{trunk_name}'s foot in G deck"),
                );
            } else if COVERS.iter().any(|(name, _)| *name == cover) {
                covers.push(&opening.name);
            } else if opening.kind == OpeningKind::Leak {
                // Its casing's seams weep into the 'tween beside it (#513): a leak, never a way.
                assert!(
                    opening.flow_area() < SEAMS,
                    "{trunk_name}: {} only weeps",
                    opening.name
                );
            } else {
                panic!(
                    "{trunk_name}: {}, a way out but to its hold or its cover",
                    opening.name
                );
            }
        }

        assert_eq!(
            hatchways, 1,
            "{trunk_name}: one hatchway down into its hold"
        );
        for (name, joins) in COVERS {
            if joins[0] == trunk_name {
                assert!(covers.contains(&name), "{trunk_name} shut by {name}");
            }
        }
    }
}

/// The 'tween a piece of it is part of: `_(port|starboard|aft|fore)_tween$` made `_tween`.
fn tween_of(cell: &str) -> String {
    for piece in PIECES {
        if let Some(head) = cell.strip_suffix(&format!("_{piece}_tween")) {
            return format!("{head}_tween");
        }
    }

    cell.to_string()
}

#[test]
fn the_pieces_of_a_tween_round_a_trunk_open_their_ports_with_it() {
    let structure = flooding::fixture_structure("titanic_britannic");
    let hit = flooding::hit("titanic_britannic_mine_ports");
    let mut ports: indexmap::IndexMap<String, String> = indexmap::IndexMap::new();
    for opening in &structure.openings {
        if opening.kind == OpeningKind::Porthole {
            ports.insert(opening.name.clone(), opening.joins[0].clone());
        }
    }

    let mut opened: Vec<String> = Vec::new();
    for port in &hit.left_open {
        assert!(
            ports.contains_key(port),
            "{port}, one of the Britannic's ports"
        );
        if let Some(cell) = ports.get(port) {
            opened.push(tween_of(cell));
        }
    }

    for (port, cell) in &ports {
        let tween = tween_of(cell);
        if opened.contains(&tween) {
            assert!(
                hit.left_open.contains(port),
                "{port}, open with {tween}'s other ports"
            );
        }
    }
}

#[test]
fn a_cover_below_decks_floats_off_from_below_and_holds_from_above() {
    // Half a metre of head on each of her covers' heads, from each side: the water under its
    // boards floats them off; the same water over them only weeps through.
    let cover = opening(structure(), "cover_no_2_hatch").expect("No. 2's cover laid");
    let mut below = SinkBake::new(
        stacked(cover, 2.0 + SMALL_HEAD, true),
        flows(),
        7200.0,
        None,
    );
    below.run(SinkBake::EVERY_STEP);
    assert!(
        event(&below, EventKind::GaveWay) > 0.0,
        "from below, it floats off"
    );
    let mut above = SinkBake::new(
        stacked(cover, 2.0 + SMALL_HEAD, false),
        flows(),
        7200.0,
        None,
    );
    above.run(SinkBake::EVERY_STEP);
    assert!(
        event(&above, EventKind::Leaking) > 0.0,
        "from above, it weeps"
    );
    assert_eq!(event(&above, EventKind::GaveWay), -1.0, "and holds");
}

/// Two tanks one over the other in a broad barge, the sea standing sea_over_floor over the
/// lower's floor, a cover with a cover's heads between them: the lower holed to the sea at its
/// floor when from_below, else the upper at its own.
fn stacked(cover: &ShipOpening, sea_over_floor: f64, from_below: bool) -> Shared<SinkStepper> {
    let mut barge = BoxBarge::new(1000.0, 1000.0, 40.0, sea_over_floor, 10.0);
    barge.section_length = 250.0;
    barge.cell(
        "under",
        Vec3::new(0.0, TANK_FLOOR, 0.0),
        Vec3::new(10.0, TANK_FLOOR + 2.0, 10.0),
        1.0,
    );
    barge.cell(
        "over",
        Vec3::new(0.0, TANK_FLOOR + 2.0, 0.0),
        Vec3::new(10.0, TANK_FLOOR + 4.0, 10.0),
        1.0,
    );
    if from_below {
        barge.hole("under", Vec3::new(5.0, TANK_FLOOR, 5.0), 0.1, true);
    } else {
        barge.hole("over", Vec3::new(5.0, TANK_FLOOR + 2.0, 0.0), 0.1, false);
    }

    barge.openings.push(ShipOpening {
        name: "cover".to_string(),
        kind: OpeningKind::Hatch,
        joins: vec!["under".to_string(), "over".to_string()],
        centre: Vec3::new(5.0, TANK_FLOOR + 2.0, 5.0),
        size: Vec3::new(3.0, 0.0, 3.0),
        starts: OpeningStart::Shut,
        leak_head: cover.leak_head,
        collapse_head: cover.collapse_head,
        leak_area: cover.leak_area,
        opens_toward: if cover.opens_toward == cover.joins[1] {
            "over".to_string()
        } else {
            String::new()
        },
        ..Default::default()
    });
    let mut structure = barge.structure();
    for section in &mut structure.sections {
        for point in &mut section.outline {
            *point = held2(*point + Vec2::new(0.0, TANK_FLOOR - barge.keel()));
        }
    }

    structure.keel_y = TANK_FLOOR;
    structure.waterline_y = TANK_FLOOR + sea_over_floor;
    let centre = structure.mass[0].centre;
    structure.mass[0].centre = Vec3::new(centre.x, TANK_FLOOR + 5.0, centre.z);
    Shared::new(SinkStepper::new(
        Arc::new(structure),
        Arc::new(HitDamage::default()),
        flows(),
    ))
}

fn flows() -> Arc<SeaPhysics> {
    let mut flows = sinking::sea();
    flows.attitude = false;
    flows.air = false;
    Arc::new(flows)
}

fn event(bake: &SinkBake, kind: EventKind) -> f64 {
    bake.events()
        .iter()
        .find(|happened| happened.kind == kind && happened.name == "cover")
        .map_or(-1.0, |happened| happened.seconds)
}
