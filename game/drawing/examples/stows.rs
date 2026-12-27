//! Lays her stowed goods in her data as solids (ADR 0486); `-- [SHIP...] [--write] [--show]`.

mod her_data;

use drawing::stowed;
use std::collections::BTreeMap;
use std::sync::Arc;

fn main() {
    let (ships, [write, show]) = her_data::asked(["--write", "--show"]);
    for name in ships {
        let layout = Arc::new(her_data::layout(&name));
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
        println!(
            "{}: {} stows {counts:?}",
            her_data::file(&name),
            stows.len()
        );
        if write {
            let text = stowed::stowed_text(&her_data::text(&name), &stows);
            her_data::write(&name, &text);
        }
    }
}
