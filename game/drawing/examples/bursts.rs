//! Lays where her rooms burst under pressure in her data (ADR 0311); `-- [SHIP...] [--write]`.

use drawing::burst_sites;

fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    let (flags, mut ships): (Vec<String>, Vec<String>) =
        std::env::args().skip(1).partition(|arg| arg == "--write");
    if ships.is_empty() {
        ships = [
            "barque",
            "ferry",
            "freighter",
            "steamer",
            "titanic",
            "trawler",
            "tug",
        ]
        .map(str::to_owned)
        .to_vec();
    }
    for name in ships {
        let relative = format!("ships/{name}.json");
        let value = sim::data::data_files::DataFiles::new(root)
            .file(&relative)
            .unwrap_or_else(|e| panic!("{relative}: {e}"));
        let read = sim::data::ship_loaders::ShipLoaders::read_ship_layout;
        let layout = read(&value, &relative, None).unwrap_or_else(|e| panic!("{e}"));
        let bursts = burst_sites::laid_bursts(&layout);
        println!("{relative}: {} bursts", bursts.len());
        for one in &bursts {
            println!(
                "  {:<34} {:?} at {:?} head {} hole {}",
                one.name, one.joins, one.centre, one.collapse_head, one.area
            );
        }
        if !flags.is_empty() {
            let path = format!("{root}/{relative}");
            let text = std::fs::read_to_string(&path).expect("her data");
            std::fs::write(&path, burst_sites::burst_text(&text, &bursts)).expect("written");
        }
    }
}
