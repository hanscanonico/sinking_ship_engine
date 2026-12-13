//! TitanicLeakageTests (Godot test_titanic_leakage.gd); seam areas from tools/titanic_leakage.py.

use crate::common;

use common::flooding;
use sim::sim_math::SimMath;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use std::sync::OnceLock;

/// (least, most) of a leak's area over its face, as Godot's 32-bit Vector2.
fn share() -> Vec2 {
    Vec2::new(1e-5, 1e-3).held()
}

fn structure() -> &'static ShipStructure {
    static TITANIC: OnceLock<ShipStructure> = OnceLock::new();
    TITANIC.get_or_init(|| flooding::structure("titanic"))
}

#[test]
fn each_trunks_casing_weeps_into_every_cell_beside_it() {
    let mut trunks = 0;
    for cell in &structure().cells {
        if !cell.name.ends_with("_trunk") {
            continue;
        }

        trunks += 1;
        let beside = beside(&cell.name);
        assert!(!beside.is_empty(), "{} stands beside cells", cell.name);
        for (other, face) in beside {
            assert_weeps(&cell.name, &other, face);
        }
    }

    assert!(trunks > 0, "her No. 1 hatch is trunked");
}

#[test]
fn the_end_wall_two_of_her_houses_share_weeps() {
    let beside = beside("officers_house");
    let at = beside
        .iter()
        .position(|(name, _)| name == "staircase_house");
    assert!(
        at.is_some(),
        "the officers' house stands against the staircase's"
    );
    if let Some(at) = at {
        assert_weeps("staircase_house", "officers_house", beside[at].1);
    }
}

/// Cells sharing an upright face with it, in her cells' order, each with the face's area.
fn beside(name: &str) -> Vec<(String, f64)> {
    let structure = structure();
    let index = structure.cell_named(name) as usize;
    let it = &structure.cells[index];
    let mut found: Vec<(String, f64)> = Vec::new();
    for (at, cell) in structure.cells.iter().enumerate() {
        if at == index {
            continue;
        }

        for axis in [0usize, 2] {
            let other = 2 - axis;
            let touches = (cell.low[axis] - it.high[axis]).abs() < 1e-4
                || (cell.high[axis] - it.low[axis]).abs() < 1e-4;
            let tall = SimMath::min(cell.high.y, it.high.y) - SimMath::max(cell.low.y, it.low.y);
            let wide = SimMath::min(cell.high[other], it.high[other])
                - SimMath::max(cell.low[other], it.low[other]);
            if touches && tall > 1e-3 && wide > 1e-3 {
                // Found on both axes: keeps its place, takes the later face (a Godot Dictionary).
                let face = (cell.name.clone(), tall * wide);
                match found.iter().position(|(had, _)| *had == cell.name) {
                    None => found.push(face),
                    Some(had) => found[had] = face,
                }
            }
        }
    }

    found
}

fn leak(a: &str, b: &str) -> Option<&'static ShipOpening> {
    structure().openings.iter().find(|opening| {
        opening.kind == OpeningKind::Leak
            && opening.joins.iter().any(|join| join == a)
            && opening.joins.iter().any(|join| join == b)
    })
}

fn assert_weeps(a: &str, b: &str, face: f64) {
    let leak = leak(a, b).unwrap_or_else(|| panic!("{a} weeps into {b}"));
    let share_of = leak.flow_area() / face;
    println!("{a} → {b}: {:.4} m² over {face:.1} m²", leak.flow_area());
    let bounds = share();
    assert!(
        share_of >= bounds.x && share_of <= bounds.y,
        "{a}'s seams into {b}, a share of its face: {share_of}"
    );
}
