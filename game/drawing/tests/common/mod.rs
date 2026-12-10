//! What the drawing's tests share: a ship's layout read from `data/`, as the client reads it
//! (`game/client/src/main.rs::load_ship`).

#![allow(dead_code, reason = "each test takes its own part of what they share")]

use sim::ship_layout::ShipLayout;
use std::sync::Arc;

pub fn data_root() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").to_owned()
}

/// A ship's layout from her data, her props handed the data's kinds.
pub fn load_ship(name: &str) -> ShipLayout {
    let root = data_root();
    let kinds = Arc::new(
        sim::prop_kinds::PropKinds::load(&root).unwrap_or_else(|e| panic!("prop kinds: {e}")),
    );
    let relative = format!("ships/{name}.json");
    let value = sim::data::data_files::DataFiles::new(&root)
        .file(&relative)
        .unwrap_or_else(|e| panic!("{relative}: {e}"));
    let mut layout =
        sim::data::ship_loaders::ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
            .unwrap_or_else(|e| panic!("{e}"));
    layout.resource_name = name.to_owned();
    layout
}

/// A ship's layout, shared: what the drawing's sortings and linings hold.
pub fn ship(name: &str) -> Arc<ShipLayout> {
    Arc::new(load_ship(name))
}

/// Every ship of her data.
pub const FLEET: [&str; 9] = [
    "barque",
    "ferry",
    "flat_deck",
    "freighter",
    "small_titanic",
    "steamer",
    "titanic",
    "trawler",
    "tug",
];
