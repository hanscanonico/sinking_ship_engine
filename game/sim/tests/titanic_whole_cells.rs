//! C#'s TitanicWholeCellsTests, test for test (from the Godot
//! tests/unit/core/test_titanic_whole_cells.gd). A cell of the Titanic's her sections fill but
//! for their outlines' simplifying is whole (#365): tools/gen_titanic.py writes a fill at or
//! over SHAPE_WHOLE, read to the four decimals it is written to, as shape 1, so no cell pokes
//! out of her (CellMap asking her hull of every point of it) by the luck of the fourth decimal.
//! Once her boiler room 2 was such a cell, a hair under whole, and the room behind its
//! watertight door stood sealed from the walk graph; her sisters' C deck cell over x
//! 19.18–36.46 (c_deck_3) was still written 0.9999, its fill a hair under SHAPE_WHOLE before
//! rounding. Her sisters are read as their structures alone (flooding::fixture_structure).

mod common;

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

/// Her deck chair store's box her sections fill but for the fourth decimal: whole.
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
