//! Where the open rails of a ship lie near a place on her; `-- SHIP X Z RADIUS`.

use drawing::rail_paths::{self, RailPaths};
use drawing::{balustrade, bulwark::Bulwarks};
use std::sync::Arc;

fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let near: Vec<f64> = args[1..]
        .iter()
        .map(|a| a.parse().expect("metres"))
        .collect();
    let kinds = Arc::new(sim::prop_kinds::PropKinds::load(root).expect("prop kinds"));
    let relative = format!("ships/{}.json", args[0]);
    let value = sim::data::data_files::DataFiles::new(root)
        .file(&relative)
        .unwrap_or_else(|e| panic!("{relative}: {e}"));
    let read = sim::data::ship_loaders::ShipLoaders::read_ship_layout;
    let mut layout = read(&value, &relative, Some(&kinds)).unwrap_or_else(|e| panic!("{e}"));
    layout.resource_name = args[0].clone();
    let paths = RailPaths::of(&layout);
    let bulwarks = Bulwarks::of(&layout, &paths);
    let open = paths.eased(|span| {
        !bulwarks.stands(span) && !balustrade::is_one(&layout, &layout.railings[span])
    });
    for (index, line) in open.iter().enumerate() {
        let Some(line) = line else { continue };
        for (what, at) in [("rail", &line.points), ("post", &line.posts)] {
            for place in rail_paths::on_deck(&layout, index, at) {
                let off = (place.x as f64 - near[0]).hypot(place.z as f64 - near[1]);
                if off < near[2] {
                    let deck = &layout.platforms[layout.railings[index].platform as usize].name;
                    println!("{index} {what} {place:.3} on {deck}");
                }
            }
        }
    }
}
