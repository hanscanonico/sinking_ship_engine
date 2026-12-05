//! What the deck's tests share (P3): the parts of `TestData` that load a ship and her
//! surfaces from the data, and the C# tests' `GoldenText` (`golden_text`), re-exported here.

use std::sync::Arc;

use sim::data::{DataFiles, ShipLoaders};
use sim::{BrawlRules, IndexRules, PropKinds, ShipLayout, Surfaces};

use super::data_root;

#[allow(unused_imports)]
pub use super::golden_text::{near, near_all, number, numbers, same, same_all, single, words};

/// The data folder, as the loaders take it.
pub fn root() -> String {
    data_root().to_string_lossy().into_owned()
}

/// TestData.Rules: the brawl's rules as the data has them, loaded anew.
pub fn rules() -> BrawlRules {
    BrawlRules::load_default(&root()).expect("the brawl's rules")
}

/// TestData.Grid: the spatial indexes' cells as the data has them.
pub fn grid() -> Arc<IndexRules> {
    Arc::new(IndexRules::load_default(&root()).expect("the grid"))
}

/// TestData.Layout: a ship's layout, whole and loaded anew, her props handed the data's kinds.
pub fn layout(name: &str) -> ShipLayout {
    let kinds = Arc::new(PropKinds::load(&root()).expect("the kinds"));
    let relative = format!("ships/{name}.json");
    let value = DataFiles::new(root()).file(&relative).expect(&relative);
    let mut layout = ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

/// TestData.Surfaces: a ship's Surfaces over a layout, on the data's grid.
pub fn surfaces(layout: &Arc<ShipLayout>) -> Surfaces {
    Surfaces::new(Arc::clone(layout), Some(grid()), None)
}
