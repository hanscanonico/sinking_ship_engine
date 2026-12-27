//! Lays her deck wares in her data as loose props (ADR 0280); `-- [SHIP...] [--write]`.

mod her_data;

use drawing::deck_life;
use std::collections::BTreeMap;
use std::sync::Arc;

fn main() {
    let (ships, [write]) = her_data::asked(["--write"]);
    for name in ships {
        let wares = deck_life::laid_wares(&Arc::new(her_data::layout(&name)));
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for ware in &wares {
            *counts.entry(ware.kind.as_str()).or_default() += 1;
        }
        println!(
            "{}: {} wares {counts:?}",
            her_data::file(&name),
            wares.len()
        );
        if write {
            let text = deck_life::wared_text(&her_data::text(&name), &wares);
            her_data::write(&name, &text);
        }
    }
}
