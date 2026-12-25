//! Lays her stowed goods in her data as solids (ADR 0486); `-- [SHIP...] [--write] [--show]`.

use drawing::stowed;
use std::collections::BTreeMap;
use std::sync::Arc;

fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    let mut ships: Vec<String> = Vec::new();
    let (mut write, mut show) = (false, false);
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--write" => write = true,
            "--show" => show = true,
            _ => ships.push(arg),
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
        let layout = Arc::new(layout);
        let stows = stowed::laid(&layout);
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for stow in &stows {
            let middle = stow.area.get_center();
            let at = sim::Vec3::new(middle.x, stow.bottom + 0.1, middle.y);
            let room = layout.room_at(at, 0.35);
            let name = usize::try_from(room).map_or("no room", |room| &layout.rooms[room].name);
            *counts.entry(name).or_default() += 1;
            if show {
                println!("  {name}: {:?} {} to {}", stow.area, stow.bottom, stow.top);
            }
        }
        println!("{relative}: {} stows {counts:?}", stows.len());
        if write {
            let path = format!("{root}/{relative}");
            let text = std::fs::read_to_string(&path).expect("her data");
            std::fs::write(&path, stowed::stowed_text(&text, &stows)).expect("her data written");
        }
    }
}
