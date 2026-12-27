//! Lays where her rooms burst under pressure in her data (ADR 0311); `-- [SHIP...] [--write]`.

mod her_data;

use drawing::burst_sites;

fn main() {
    let (ships, [write]) = her_data::asked(["--write"]);
    for name in ships {
        let layout = her_data::layout(&name);
        if layout.rooms.is_empty() {
            continue;
        }
        let bursts = burst_sites::laid_bursts(&layout);
        println!("{}: {} bursts", her_data::file(&name), bursts.len());
        for one in &bursts {
            println!(
                "  {:<34} {:?} at {:?} head {} hole {}",
                one.name, one.joins, one.centre, one.collapse_head, one.area
            );
        }
        if write {
            let text = burst_sites::burst_text(&her_data::text(&name), &bursts);
            her_data::write(&name, &text);
        }
    }
}
