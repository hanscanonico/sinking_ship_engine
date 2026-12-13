//! TitanicWholeCellsTests, from the Godot tests/unit/core/test_titanic_whole_cells.gd.

use crate::common;

use common::flooding;

/// gen_titanic.py's SHAPE_WHOLE.
const SHAPE_WHOLE: f64 = 0.9999;

#[test]
fn no_cell_of_hers_is_a_hair_under_whole() {
    let ships = [
        ("titanic", flooding::structure("titanic")),
        (
            "titanic_olympic_1913",
            flooding::fixture_structure("titanic_olympic_1913"),
        ),
        (
            "titanic_britannic",
            flooding::fixture_structure("titanic_britannic"),
        ),
    ];
    for (name, structure) in ships {
        let near: Vec<String> = structure
            .cells
            .iter()
            .filter(|cell| cell.shape >= SHAPE_WHOLE && cell.shape < 1.0)
            .map(|cell| format!("{} {:?}", cell.name, cell.shape))
            .collect();
        assert!(
            near.is_empty(),
            "{name}: cells a hair under whole, not written whole: {near:?}"
        );
    }
}

#[test]
fn her_deck_chair_store_is_whole() {
    let mut found = false;
    for cell in &flooding::structure("titanic").cells {
        if cell.name == "deck_chair_store" {
            found = true;
            assert_eq!(cell.shape, 1.0, "her deck chair store is whole");
        }
    }

    assert!(found, "her deck chair store is a cell of hers");
}
