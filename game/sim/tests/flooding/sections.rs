//! HalfBreadthTests and SectionAtTests: ShipStructure's index over her sections answers as the
//! scan does, on every ship and on sections out of order, overlapping or changed. C# holds a
//! section by reference (`Is.SameAs`); here a section answered is a copy, so it is known by its
//! X and length (every structure here has its sections at distinct X). C#'s null sections have
//! no Rust form (a list never holds None): those cases are left out, and so is
//! TheMatchsDataHashDoesNotSeeTheIndex (MatchConfig is work package P2's).

use crate::common::flooding;
use sim::sinking::{HullSection, ShipStructure};
use sim::vec2::Vec2;
use sim::SimMath;

const SHIPS: [&str; 6] = [
    "titanic",
    "small_titanic",
    "steamer",
    "trawler",
    "tug",
    "barque",
];

fn next_up(value: f64) -> f64 {
    stepped(value, 1)
}

fn next_down(value: f64) -> f64 {
    stepped(value, -1)
}

fn stepped(value: f64, way: i64) -> f64 {
    if value == 0.0 {
        return f64::from_bits(1) * way as f64;
    }

    let bits = value.to_bits() as i64 + if value > 0.0 { way } else { -way };
    f64::from_bits(bits as u64)
}

fn named(section: &Option<HullSection>) -> String {
    match section {
        None => "none".to_string(),
        Some(section) => format!("the section at {} of {}", section.x, section.length),
    }
}

fn same(a: &Option<HullSection>, b: &Option<HullSection>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.x.to_bits() == b.x.to_bits()
                && a.length.to_bits() == b.length.to_bits()
                && a.outline == b.outline
        }
        _ => false,
    }
}

mod half_breadth {
    use super::*;

    const STEP: f64 = 0.37;
    const PAST: f64 = 3.0;

    #[test]
    fn every_ship_answers_as_the_scan_does() {
        for ship in SHIPS {
            let structure = flooding::structure(ship);
            let ys = [
                structure.keel_y,
                SimMath::lerp(structure.keel_y, structure.waterline_y, 0.5),
                structure.waterline_y,
                structure.waterline_y + 4.0,
            ];
            let aft = structure.sections[0].x - (structure.sections[0].length * 0.5);
            let to = aft + structure.length() + PAST;
            assert_eq!(
                first_wrong(&structure, aft - PAST, to, STEP, &ys),
                "",
                "{ship}"
            );
            for section in &structure.sections {
                for at in [section.x, next_down(section.x), next_up(section.x)] {
                    assert_eq!(wrong_at(&structure, at, &ys), "", "{ship} at a middle");
                }
            }
        }
    }

    #[test]
    fn sections_out_of_order_fall_back_to_the_scan() {
        let structure = with_sections(vec![
            section(0.0, 2.0, 1.0),
            section(3.0, 2.0, 1.0),
            section(2.5, 1.0, 1.0),
            section(5.0, 2.0, 1.0),
        ]);
        assert_eq!(first_wrong(&structure, -2.0, 7.0, 0.01, &[0.0, 0.5]), "");
    }

    #[test]
    fn a_change_to_her_sections_is_never_answered_stale() {
        let mut structure = with_sections(vec![
            section(0.0, 2.0, 1.0),
            section(2.0, 2.0, 1.0),
            section(4.0, 2.0, 1.0),
        ]);
        let ys = [0.0, 0.5];
        assert_eq!(first_wrong(&structure, -2.0, 6.0, 0.01, &ys), "");
        structure.sections[0].x = 1.0;
        assert_eq!(
            first_wrong(&structure, -2.0, 6.0, 0.01, &ys),
            "",
            "a section moved"
        );
        structure.sections.push(section(6.0, 2.0, 2.0));
        assert_eq!(
            first_wrong(&structure, -2.0, 8.0, 0.01, &ys),
            "",
            "one appended"
        );
    }

    fn first_wrong(structure: &ShipStructure, from: f64, to: f64, step: f64, ys: &[f64]) -> String {
        let count = ((to - from) / step).ceil() as i32;
        for index in 0..count + 1 {
            let wrong = wrong_at(structure, from + (f64::from(index) * step), ys);
            if !wrong.is_empty() {
                return wrong;
            }
        }

        String::new()
    }

    fn wrong_at(structure: &ShipStructure, x: f64, ys: &[f64]) -> String {
        for &y in ys {
            for way in [1, -1] {
                let found = structure.half_breadth(x, y, way);
                let scanned = structure.half_breadth_by_scan(x, y, way);
                if found.to_bits() != scanned.to_bits() {
                    return format!("x {x} y {y} way {way}: {found}, the scan {scanned}");
                }
            }
        }

        String::new()
    }

    fn section(x: f64, length: f64, half_width: f64) -> HullSection {
        HullSection {
            x,
            length,
            outline: vec![
                Vec2::new(-half_width * 0.5, -1.0),
                Vec2::new(half_width * 0.5, -1.0),
                Vec2::new(half_width, 1.0),
                Vec2::new(-half_width, 1.0),
            ],
        }
    }
}

mod section_at {
    use super::*;

    const STEP: f64 = 0.037;
    const PAST: f64 = 6.0;

    #[test]
    fn every_ship_answers_as_the_scan_does() {
        for ship in SHIPS {
            let structure = flooding::structure(ship);
            let aft = structure.sections[0].x - (structure.sections[0].length * 0.5);
            let wrong = first_wrong(
                &structure,
                aft - PAST,
                aft + structure.length() + PAST,
                STEP,
            );
            assert_eq!(wrong, "", "{ship}");

            // Every end exactly, and the float either side of it.
            let standing = structure.sections_as_they_stand();
            for section in &structure.sections {
                let ends = [
                    section.x - (section.length * 0.5),
                    section.x + (section.length * 0.5),
                ];
                for end in ends {
                    for at in [end, next_down(end), next_up(end)] {
                        let scanned = structure.section_at_by_scan(at);
                        assert!(same(&structure.section_at(at), &scanned), "{ship} at {at}");
                        assert!(
                            same(&standing(at), &scanned),
                            "{ship} at {at}, as her sections stand"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn touching_ends() {
        let structure = with_sections(vec![
            section(0.0, 2.0),
            section(2.0, 2.0),
            section(4.0, 2.0),
        ]);
        assert_eq!(first_wrong(&structure, -3.0, 8.0, 0.01), "");
        assert!(
            same(
                &structure.section_at(1.0),
                &Some(structure.sections[1].clone())
            ),
            "the fore end is out, the after in"
        );
        assert!(same(
            &structure.section_at(-1.0),
            &Some(structure.sections[0].clone())
        ));
        assert!(
            structure.section_at(5.0).is_none(),
            "her fore end is past her"
        );
        assert!(structure.section_at(f64::NAN).is_none());
    }

    #[test]
    fn overlaps_and_gaps_answer_as_the_scan_does() {
        let structure = with_sections(vec![
            section(0.0, 2.0),
            section(1.9, 2.0),
            section(4.5, 2.0),
            section(5.5, 2.0),
        ]);
        assert_eq!(first_wrong(&structure, -2.0, 8.0, 0.01), "");
    }

    #[test]
    fn sections_out_of_order_fall_back_to_the_scan() {
        let structure = with_sections(vec![
            section(4.0, 2.0),
            section(0.0, 2.0),
            section(2.0, 6.0),
        ]);
        assert_eq!(first_wrong(&structure, -2.0, 7.0, 0.01), "");
        assert!(same(
            &structure.section_at(0.5),
            &Some(structure.sections[1].clone())
        ));
        assert!(same(
            &structure.section_at(1.0),
            &Some(structure.sections[2].clone())
        ));
    }

    #[test]
    fn a_change_to_her_sections_is_never_answered_stale() {
        let mut structure = with_sections(vec![section(0.0, 2.0), section(2.0, 2.0)]);
        assert!(same(
            &structure.section_at(2.5),
            &Some(structure.sections[1].clone())
        ));
        structure.sections.push(section(4.0, 2.0));
        assert!(
            same(
                &structure.section_at(4.5),
                &Some(structure.sections[2].clone())
            ),
            "one appended"
        );
        structure.sections[0].length = 6.0;
        assert!(
            same(
                &structure.section_at(2.5),
                &Some(structure.sections[0].clone())
            ),
            "a section lengthened"
        );
        structure.sections[0].x = -10.0;
        assert!(
            same(
                &structure.section_at(2.5),
                &Some(structure.sections[1].clone())
            ),
            "a section moved"
        );
        structure.sections[1] = section(2.0, 0.5);
        assert!(structure.section_at(2.5).is_none(), "a section replaced");
        assert_eq!(first_wrong(&structure, -14.0, 7.0, 0.01), "");
    }

    fn first_wrong(structure: &ShipStructure, from: f64, to: f64, step: f64) -> String {
        let standing = structure.sections_as_they_stand();
        let count = ((to - from) / step).ceil() as i32;
        for index in 0..count + 1 {
            let x = from + (f64::from(index) * step);
            let found = structure.section_at(x);
            let scanned = structure.section_at_by_scan(x);
            if !same(&found, &scanned) {
                return format!("x {x}: {}, the scan {}", named(&found), named(&scanned));
            }

            let stood = standing(x);
            if !same(&stood, &scanned) {
                return format!(
                    "x {x}: {} as her sections stand, the scan {}",
                    named(&stood),
                    named(&scanned)
                );
            }
        }

        String::new()
    }

    fn section(x: f64, length: f64) -> HullSection {
        HullSection {
            x,
            length,
            outline: Vec::new(),
        }
    }
}

#[test]
fn cells_after_a_name_are_found() {
    // ShipStructureTests, its null cell left out: CellNamed finds a cell by its name, -1 none.
    let structure = flooding::structure("steamer");
    let second = structure.cells[1].name.clone();
    assert_eq!(structure.cell_named(&second), 1);
    assert_eq!(structure.cell_named("nowhere"), -1);
}

fn with_sections(sections: Vec<HullSection>) -> ShipStructure {
    let mut structure = ShipStructure::default();
    structure.sections = sections;
    structure
}
