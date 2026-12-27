//! Marks her free-standing furniture loose in her data (ADR 0255); `-- [SHIP...] [--write]`.

mod her_data;

use drawing::furniture_kind::FurnitureKind;
use drawing::{furnishing, room_furniture};
use std::collections::BTreeMap;

fn main() {
    let (ships, [write]) = her_data::asked(["--write"]);
    for name in ships {
        let layout = her_data::layout(&name);
        let mut counts: BTreeMap<FurnitureKind, (usize, usize)> = BTreeMap::new();
        for piece in room_furniture::of(&layout) {
            let entry = counts.entry(piece.kind).or_default();
            entry.0 += 1;
            entry.1 += usize::from(piece.blocker.loose);
        }
        let (loosened, marked) = furnishing::loosened_text(&her_data::text(&name), &layout);
        println!("{}: {marked} to mark loose", her_data::file(&name));
        for (kind, (count, loose)) in counts {
            if kind.loose() {
                println!("  {:<14} {count:>5}, {loose} marked", kind.name());
            }
        }
        if write && marked > 0 {
            her_data::write(&name, &loosened);
            println!("  written");
        }
    }
}
