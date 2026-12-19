//! Furnishes her plain rooms in her data (ADR 0134): `-- [SHIP [DATA]]`, the Titanic in `data/`.

use drawing::furnishing;
use std::collections::BTreeMap;
use std::sync::Arc;

fn main() {
    let name = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "titanic".to_owned());
    let root = std::env::args()
        .nth(2)
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").to_owned());
    let root = root.as_str();
    let relative = format!("ships/{name}.json");
    let kinds = Arc::new(sim::prop_kinds::PropKinds::load(root).expect("prop kinds"));
    let value = sim::data::data_files::DataFiles::new(root)
        .file(&relative)
        .unwrap_or_else(|e| panic!("{relative}: {e}"));
    let layout =
        sim::data::ship_loaders::ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
            .unwrap_or_else(|e| panic!("{e}"));
    let rules = sim::brawl_rules::BrawlRules::load_default(root).expect("brawl rules");
    let path = format!("{root}/{relative}");
    let text = std::fs::read_to_string(&path).expect("her data");
    let (furnished, made) = furnishing::refurnished(&text, &layout, &rules);
    std::fs::write(&path, furnished).expect("her data written");

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for blocker in &made {
        *counts.entry(blocker.name.as_str()).or_default() += 1;
    }
    println!("{relative}: {} furnished", made.len());
    for (kind, count) in counts {
        println!("  {kind}: {count}");
    }
}
