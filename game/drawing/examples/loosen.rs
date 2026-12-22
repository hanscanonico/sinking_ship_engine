//! Marks her free-standing furniture loose in her data (ADR 0255); `-- [SHIP...] [--write]`.

use drawing::furniture_kind::FurnitureKind;
use drawing::{furnishing, room_furniture};
use std::collections::BTreeMap;
use std::sync::Arc;

fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    let mut ships: Vec<String> = Vec::new();
    let mut write = false;
    for arg in std::env::args().skip(1) {
        if arg == "--write" {
            write = true;
        } else {
            ships.push(arg);
        }
    }
    if ships.is_empty() {
        ships = std::fs::read_dir(format!("{root}/ships"))
            .expect("her ships")
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".json").map(str::to_owned)
            })
            .collect();
        ships.sort();
    }
    let kinds = Arc::new(sim::prop_kinds::PropKinds::load(root).expect("prop kinds"));
    for name in ships {
        let relative = format!("ships/{name}.json");
        let value = sim::data::data_files::DataFiles::new(root)
            .file(&relative)
            .unwrap_or_else(|e| panic!("{relative}: {e}"));
        let layout =
            sim::data::ship_loaders::ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
                .unwrap_or_else(|e| panic!("{e}"));
        let mut counts: BTreeMap<FurnitureKind, (usize, usize)> = BTreeMap::new();
        for piece in room_furniture::of(&layout) {
            let entry = counts.entry(piece.kind).or_default();
            entry.0 += 1;
            entry.1 += usize::from(piece.blocker.loose);
        }
        let path = format!("{root}/{relative}");
        let text = std::fs::read_to_string(&path).expect("her data");
        let (loosened, marked) = furnishing::loosened_text(&text, &layout);
        println!("{relative}: {marked} to mark loose");
        for (kind, (count, loose)) in counts {
            if kind.loose() {
                println!("  {:<14} {count:>5}, {loose} marked", kind.name());
            }
        }
        if write && marked > 0 {
            std::fs::write(&path, loosened).expect("her data written");
            println!("  written");
        }
    }
}
