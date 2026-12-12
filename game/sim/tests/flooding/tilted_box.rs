//! TiltedBoxGoldenTests: TiltedBox held to what the Godot game's answers, to the last bit —
//! the three exact boxes as given, and her cells as the sim loads them.

use indexmap::IndexMap;

use crate::common::flooding;
use crate::common::golden_text::{self, same, same_all};
use sim::sinking::{ShipStructure, TiltedBox};
use sim::vec3::Vec3;

#[test]
fn exact_boxes_answer_as_godots_to_the_last_bit() {
    let mut boxes: IndexMap<String, TiltedBox> = IndexMap::new();
    let mut asked = 0;
    for line in golden_text::lines("tilted_box") {
        let words = golden_text::words(&line);
        let what = line.as_str();
        match words[0] {
            "box" => {
                let given = golden_text::numbers(&words, 2, 11);
                let made = TiltedBox::new(
                    Vec3::new(given[0], given[1], given[2]),
                    Vec3::new(given[3], given[4], given[5]),
                    given[6],
                    given[7],
                    given[8],
                );
                same(made.capacity(), given[6], what);
                same(made.full_area(), given[7], what);
                same(made.sideways(), given[8], what);
                same(made.bottom(), given[9], what);
                same(made.top(), given[10], what);
                boxes.insert(words[1].to_string(), made);
            }
            "turn" => {
                let given = golden_text::numbers(&words, 2, 5);
                let held = boxes.get_mut(words[1]).unwrap();
                held.turn(given[0], given[1], given[2]);
                same(held.bottom(), given[3], what);
                same(held.top(), given[4], what);
            }
            "at" => {
                let given = golden_text::numbers(&words, 2, 6);
                let held = boxes.get_mut(words[1]).unwrap();
                let water = held.volume(given[0]);
                same(water, given[1], &format!("{what}: volume"));
                same_all(
                    &held.centre(given[0]),
                    &[given[2], given[3], given[4]],
                    &format!("{what}: centre"),
                );
                same(held.height(water), given[5], &format!("{what}: height"));
                asked += 1;
            }
            "height" => {
                let given = golden_text::numbers(&words, 2, 8);
                let held = boxes.get_mut(words[1]).unwrap();
                for index in 0..4 {
                    same(
                        held.height(given[index]),
                        given[4 + index],
                        &format!("{what} [{index}]"),
                    );
                }
            }
            "common" => {
                let mut a = boxes.swap_remove(words[1]).unwrap();
                let mut b = boxes.swap_remove(words[2]).unwrap();
                let mut breaks = [a.bottom(), a.top(), b.bottom(), b.top()];
                let level = TiltedBox::common_level(
                    &mut a,
                    &mut b,
                    &mut breaks,
                    golden_text::number(words[3]),
                );
                same(level, golden_text::number(words[4]), what);
                boxes.insert(words[1].to_string(), a);
                boxes.insert(words[2].to_string(), b);
                asked += 1;
            }
            "cell" => {}
            _ => panic!("an unknown line: {line}"),
        }
    }

    assert_eq!(asked, 282, "the lines were read");
}

#[test]
fn her_cells_as_loaded_answer_to_the_last_bit() {
    crate::common::on_reference(|| {
        let sea = flooding::sea();
        let mut ships: IndexMap<String, ShipStructure> = IndexMap::new();
        let mut asked = 0;
        for line in golden_text::lines("tilted_box") {
            let words = golden_text::words(&line);
            if words[0] != "cell" {
                continue;
            }

            let structure = ships
                .entry(words[1].to_string())
                .or_insert_with(|| flooding::structure(words[1]));
            let given = golden_text::numbers(&words, 3, 13);
            let cell = &structure.cells[words[2].parse::<usize>().unwrap()];
            let mut held = TiltedBox::of(cell, &sea);
            held.turn(given[0], given[1], given[2]);
            same(held.capacity(), given[3], &format!("{line}: capacity"));
            same(held.full_area(), given[4], &format!("{line}: full area"));
            same(held.bottom(), given[5], &format!("{line}: bottom"));
            same(held.top(), given[6], &format!("{line}: top"));
            same(held.volume(given[7]), given[8], &format!("{line}: volume"));
            same(held.height(given[8]), given[9], &format!("{line}: height"));
            same_all(
                &held.centre(given[7]),
                &[given[10], given[11], given[12]],
                &format!("{line}: centre"),
            );
            asked += 1;
        }

        assert_eq!(asked, 54, "the lines were read");
    });
}
