//! Where the open rails of a ship lie near a place on her; `-- SHIP X Z RADIUS`.

mod her_data;

use drawing::rail_paths::{self, RailPaths};
use drawing::{balustrade, bulwark::Bulwarks};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let near: Vec<f64> = args[1..]
        .iter()
        .map(|a| a.parse().expect("metres"))
        .collect();
    let layout = her_data::layout(&args[0]);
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
