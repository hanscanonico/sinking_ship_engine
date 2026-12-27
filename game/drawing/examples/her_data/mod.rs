//! Her data as these tools read and write it: `Fleet::layout`'s has its loose pieces taken out.

#![allow(dead_code, reason = "each tool compiles it anew and uses its own part")]

use sim::data::data_files::DataFiles;
use sim::data::ship_loaders::ShipLoaders;
use sim::prop_kinds::PropKinds;
use sim::ship_layout::ShipLayout;
use std::path::Path;
use std::sync::Arc;

pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");

pub fn every_ship() -> Vec<String> {
    sim::prop_kinds::json_names(&Path::new(ROOT).join("ships"))
}

/// The ships named on the command line, every one where none is, and which of `flags` were given.
pub fn asked<const N: usize>(flags: [&str; N]) -> (Vec<String>, [bool; N]) {
    let mut given = [false; N];
    let mut ships = Vec::new();
    for arg in std::env::args().skip(1) {
        match flags.iter().position(|flag| *flag == arg) {
            Some(at) => given[at] = true,
            None => ships.push(arg),
        }
    }
    if ships.is_empty() {
        ships = every_ship();
    }
    (ships, given)
}

/// Under `ROOT`, and as the tools name her in what they print.
pub fn file(ship: &str) -> String {
    format!("ships/{ship}.json")
}

pub fn layout(ship: &str) -> ShipLayout {
    let relative = file(ship);
    let kinds = Arc::new(PropKinds::load(ROOT).expect("prop kinds"));
    let value = DataFiles::new(ROOT)
        .file(&relative)
        .unwrap_or_else(|e| panic!("{relative}: {e}"));
    let mut layout = ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
        .unwrap_or_else(|e| panic!("{e}"));
    layout.resource_name = ship.to_owned();
    layout
}

pub fn text(ship: &str) -> String {
    std::fs::read_to_string(format!("{ROOT}/{}", file(ship))).expect("her data")
}

pub fn write(ship: &str, text: &str) {
    std::fs::write(format!("{ROOT}/{}", file(ship)), text).expect("her data written");
}
