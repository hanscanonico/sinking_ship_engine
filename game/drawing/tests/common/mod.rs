//! A ship's layout read from `data/` as the client reads it (`game/client`'s `load_ship`).

#![allow(dead_code, reason = "each test takes its own part of what they share")]

use drawing::bodywork::{self, Bodywork};
use drawing::ship_drawing::BodyScope;
use drawing::MeshBuilder;
use sim::ship_layout::ShipLayout;
use std::sync::Arc;

pub fn data_root() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").to_owned()
}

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

pub fn ship(name: &str) -> Arc<ShipLayout> {
    Arc::new(load_ship(name))
}

pub fn body(layout: &Arc<ShipLayout>) -> MeshBuilder {
    Bodywork::of(layout, BodyScope::NO_KIT, None, &bodywork::threads).builder()
}

pub const FLEET: [&str; 8] = [
    "barque",
    "ferry",
    "flat_deck",
    "freighter",
    "steamer",
    "titanic",
    "trawler",
    "tug",
];
