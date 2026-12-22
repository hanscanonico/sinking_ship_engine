//! Her plain rooms furnished in her data (ADR 0134).

use crate::common;

use drawing::furnishing;
use drawing::furniture_kind::FurnitureKind;
use drawing::room_furniture::{self, FURNITURE_HEIGHT};
use sim::brawl_rules::BrawlRules;
use sim::ship_blocker::ShipBlocker;
use std::collections::BTreeMap;

fn furnished(layout: &sim::ship_layout::ShipLayout) -> Vec<(usize, &ShipBlocker)> {
    let pieces = layout.blockers.iter().enumerate();
    pieces
        .filter(|(_, blocker)| furnishing::is_furnished(blocker))
        .collect()
}

fn rules() -> BrawlRules {
    BrawlRules::load_default(&common::data_root()).expect("brawl rules")
}

#[test]
fn her_data_is_what_the_furnisher_writes() {
    let layout = common::ship("titanic");
    let path = format!("{}/ships/titanic.json", common::data_root());
    let text = std::fs::read_to_string(path).expect("her data");
    assert!(
        furnishing::refurnished(&text, &layout, &rules()).0 == text,
        "data/ships/titanic.json is not as the furnisher leaves it: \
         cargo run --release -p drawing --example furnish"
    );
}

#[test]
fn only_the_titanic_is_furnished_by_name() {
    for name in common::FLEET {
        let layout = common::ship(name);
        let count = furnished(&layout).len();
        assert_eq!(
            count > 0,
            name == "titanic",
            "{name}: {count} furnished boxes"
        );
    }
}

#[test]
fn every_plan_finds_room_for_its_pieces() {
    let layout = common::ship("titanic");
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, blocker) in furnished(&layout) {
        *counts.entry(blocker.name.as_str()).or_default() += 1;
    }
    for (kind, least) in [
        (FurnitureKind::Berth, 80),
        (FurnitureKind::WritingDesk, 30),
        (FurnitureKind::Chair, 20),
        (FurnitureKind::MessTable, 20),
        (FurnitureKind::Bench, 2),
        (FurnitureKind::Settee, 30),
        (FurnitureKind::Armchair, 10),
        (FurnitureKind::Counter, 70),
        (FurnitureKind::Bathtub, 120),
        (FurnitureKind::WashBasin, 100),
        (FurnitureKind::WaterCloset, 100),
        (FurnitureKind::LinenShelves, 8),
        (FurnitureKind::BakeOven, 2),
        (FurnitureKind::Range, 10),
        (FurnitureKind::GymRower, 2),
        (FurnitureKind::GymCycle, 2),
        (FurnitureKind::GymHorse, 2),
        (FurnitureKind::BarberChair, 4),
    ] {
        let found = counts.get(kind.name()).copied().unwrap_or(0);
        assert!(
            found >= least,
            "{}: {found}, fewer than {least}",
            kind.name()
        );
    }
}

/// The names of the furnished pieces standing in the first room of that name, sorted.
fn held<'a>(layout: &'a sim::ship_layout::ShipLayout, name: &str) -> Vec<&'a str> {
    let room = layout
        .rooms
        .iter()
        .find(|room| room.name == name)
        .unwrap_or_else(|| panic!("no room {name}"));
    let mut names: Vec<&str> = furnished(layout)
        .into_iter()
        .filter(|(_, piece)| {
            (piece.bottom - room.floor_height).abs() < 1e-9 && room.area.encloses(piece.area)
        })
        .map(|(_, piece)| piece.name.as_str())
        .collect();
    names.sort_unstable();
    names
}

/// ADR 0243.
#[test]
fn her_surgery_and_her_butchers_shop_are_furnished() {
    let layout = common::ship("titanic");
    assert_eq!(
        held(&layout, "surgery"),
        [
            "berth",
            "chair",
            "linen_shelves",
            "wash_basin",
            "writing_desk"
        ]
    );
    assert_eq!(held(&layout, "butcher's shop"), ["counter"; 3]);
}

/// ADR 0245.
#[test]
fn her_offices_have_a_desk_and_its_chair() {
    let layout = common::ship("titanic");
    let one = ["chair", "writing_desk"];
    for office in ["purser's office", "chart room", "Marconi room"] {
        assert_eq!(held(&layout, office), one, "{office}");
    }
    let two = ["chair", "chair", "writing_desk", "writing_desk"];
    assert_eq!(held(&layout, "enquiry office"), two);
    assert!(held(&layout, "officers' mess")
        .iter()
        .all(|&name| name != "writing_desk"));
}

/// ADR 0248.
#[test]
fn a_pantry_is_furnished_beside_her_own_presses_and_by_its_size() {
    let layout = common::ship("titanic");
    let cells = || {
        layout
            .rooms
            .iter()
            .filter(|room| room.name == "first-class pantry")
    };
    let own = layout.blockers.iter().filter(|blocker| {
        !furnishing::is_furnished(blocker)
            && blocker.name.is_empty()
            && blocker.area.get_area() > 20.0
            && cells().any(|room| {
                (room.floor_height - blocker.bottom).abs() < 1e-9
                    && room.area.has_point(blocker.area.get_center())
            })
    });
    assert_eq!(own.count(), 2, "her own hot presses");
    let counters = furnished(&layout)
        .into_iter()
        .filter(|(_, piece)| {
            piece.name == "counter"
                && cells().any(|room| {
                    (room.floor_height - piece.bottom).abs() < 1e-9
                        && room.area.encloses(piece.area)
                })
        })
        .count();
    assert_eq!(counters, 12);
}

/// ADR 0246.
#[test]
fn her_turkish_bath_has_couches_and_chairs() {
    let layout = common::ship("titanic");
    let cooling = held(&layout, "Turkish bath, cooling room");
    assert_eq!(
        cooling,
        ["armchair", "armchair", "settee", "settee", "settee"]
    );
    assert_eq!(held(&layout, "Turkish bath, hot room"), ["armchair"; 2]);
    let shampooing = held(&layout, "Turkish bath, shampooing room");
    assert_eq!(shampooing, ["berth", "wash_basin"]);
    assert!(held(&layout, "Turkish bath lobby").is_empty());
}

#[test]
fn each_piece_stands_on_a_floor_clear_of_every_other_box() {
    let layout = common::ship("titanic");
    let pieces = furnished(&layout);
    for &(index, piece) in &pieces {
        assert!(
            piece.name == furnishing::PARTITION || piece.top - piece.bottom <= FURNITURE_HEIGHT,
            "{index}: too tall"
        );
        assert!(
            layout.rooms.iter().any(|room| {
                (room.floor_height - piece.bottom).abs() < 1e-9
                    && room.area.grow(0.001).encloses(piece.area)
            }),
            "{index} ({}): not in one room on its floor",
            piece.name
        );
        let inner = piece.area.grow(-0.001);
        for (other, blocker) in layout.blockers.iter().enumerate() {
            if other == index || blocker.top <= piece.bottom || blocker.bottom >= piece.top {
                continue;
            }
            let plan = if blocker.shape == sim::ship_blocker::BlockerShape::Box {
                blocker.area
            } else {
                sim::rect2::Rect2::from_xywh(
                    blocker.centre.x - blocker.radius,
                    blocker.centre.y - blocker.radius,
                    blocker.radius * 2.0,
                    blocker.radius * 2.0,
                )
            };
            assert!(
                !plan.intersects(inner, false),
                "{index} ({}) stands in box {other} ({:?})",
                piece.name,
                blocker.name
            );
        }
    }
}

#[test]
fn no_piece_stands_on_a_spawn_or_a_bonus_spot() {
    let layout = common::ship("titanic");
    let radius = rules().body_radius;
    let spots = layout
        .spawns
        .iter()
        .copied()
        .chain(layout.bonus_spots.iter().map(|spot| spot.point));
    let pieces = furnished(&layout);
    for spot in spots {
        for &(index, piece) in &pieces {
            let near = (spot.y - piece.bottom).abs() < 1.0;
            assert!(
                !(near
                    && piece
                        .area
                        .grow(radius)
                        .has_point(sim::vec2::Vec2::new(spot.x, spot.z))),
                "{index} ({}) stands within a body of {spot:?}",
                piece.name
            );
        }
    }
}

#[test]
fn the_drawing_takes_each_furnished_box_for_its_kind() {
    let layout = common::ship("titanic");
    let drawn: BTreeMap<usize, FurnitureKind> = room_furniture::of(&layout)
        .into_iter()
        .map(|piece| (piece.index, piece.kind))
        .collect();
    for (index, piece) in furnished(&layout) {
        assert_eq!(
            drawn.get(&index).copied(),
            FurnitureKind::named(&piece.name),
            "{index} ({})",
            piece.name
        );
    }
}

#[test]
fn her_numbers_are_written_as_her_data_writes_them() {
    assert_eq!(furnishing::number(5.0), "5.0");
    assert_eq!(furnishing::number(-0.0), "0.0");
    assert_eq!(furnishing::number(-5.9375), "-5.9375");
    assert_eq!(furnishing::number(0.700_000_000_1), "0.7");
    assert_eq!(furnishing::number(-116.717_549), "-116.7175");
}
