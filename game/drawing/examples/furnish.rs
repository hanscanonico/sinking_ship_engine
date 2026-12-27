//! Furnishes her plain rooms in her data (ADR 0134); `-- SHIP` for another than the Titanic.

mod her_data;

use drawing::furnishing;
use std::collections::BTreeMap;

fn main() {
    let name = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "titanic".to_owned());
    let rules = sim::brawl_rules::BrawlRules::load_default(her_data::ROOT).expect("brawl rules");
    let layout = her_data::layout(&name);
    let (furnished, made) = furnishing::refurnished(&her_data::text(&name), &layout, &rules);
    her_data::write(&name, &furnished);

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for blocker in &made {
        *counts.entry(blocker.name.as_str()).or_default() += 1;
    }
    println!("{}: {} furnished", her_data::file(&name), made.len());
    for (kind, count) in counts {
        println!("  {kind}: {count}");
    }
}
