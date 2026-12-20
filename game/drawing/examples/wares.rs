//! Lays her deck wares in her data as loose props (ADR 0280); `-- [SHIP...] [--write]`.

use drawing::deck_life;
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
        let read = sim::data::ship_loaders::ShipLoaders::read_ship_layout;
        let mut layout = read(&value, &relative, Some(&kinds)).unwrap_or_else(|e| panic!("{e}"));
        layout.resource_name = name;
        let wares = deck_life::laid_wares(&Arc::new(layout));
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for ware in &wares {
            *counts.entry(ware.kind.as_str()).or_default() += 1;
        }
        println!("{relative}: {} wares {counts:?}", wares.len());
        if write {
            let path = format!("{root}/{relative}");
            let text = std::fs::read_to_string(&path).expect("her data");
            std::fs::write(&path, deck_life::wared_text(&text, &wares)).expect("her data written");
        }
    }
}
