//! Her water inside as `FloodField` runs it, from above, by the CPU alone (ADR 0159).
//! ```sh
//! cargo run --profile play -p last_one_dry --example flood_map -- [ship [X Y Z [FROM TO EVERY]]]
//! ```

use drawing::flood_field::{FloodField, Flooding};
use drawing::flood_pool::SEEN;
use image::{Rgb, RgbImage};
use sim::match_args::{MatchArgs, RunMatch};
use sim::ticks::Ticks;
use sim::Vec3;
use std::sync::Arc;
use std::time::Instant;

/// Pixels a column.
const SCALE: u32 = 4;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ship = args.first().map_or("titanic", String::as_str);
    let number = |at: usize, or: f64| args.get(at).and_then(|a| a.parse().ok()).unwrap_or(or);
    let eye = Vec3::new(number(1, 60.0), number(2, -4.4), number(3, 0.0));
    let (from, to, every) = (number(4, 0.0), number(5, 300.0), number(6, 10.0));
    let given = [
        format!("--ship={ship}"),
        "--seed=1701".into(),
        "--seats=8".into(),
        format!("--data={}", bots::data_root()),
    ];
    let mut problems = Vec::new();
    let config = RunMatch::chosen_config(&MatchArgs::parse(&given), &mut problems)
        .unwrap_or_else(|| panic!("no match: {}", problems.join("; ")));
    let schedule = config.schedule();
    let plan = last_one_dry::sinking::plan::SinkingPlan::of(&config, &schedule, None);
    let of = plan.waters[0].as_ref().expect("her water");
    let made = Instant::now();
    let mut field = last_one_dry::sinking::water::flood_field(of);
    println!("made in {:.0} ms", made.elapsed().as_secs_f64() * 1e3);
    std::fs::create_dir_all("flood-out").expect("flood-out");

    let hit = schedule.hit_tick().max(0);
    println!("hit at {:.1} s", hit as f64 * Ticks::SECONDS_PER_TICK);
    let tick_of = |seconds: f64| hit + (seconds / Ticks::SECONDS_PER_TICK) as i32;
    let (mut spent, mut worst, mut frames) = (0.0f64, 0.0f64, 0);
    let mut next = from;
    for tick in tick_of(from)..=tick_of(to).min(schedule.end_tick()) {
        let pose = schedule.pose_at(tick);
        let basis = pose.transform.basis;
        let up = Vec3::new(basis.x().y, basis.y().y, basis.z().y);
        let started = Instant::now();
        field.show(&Flooding {
            levels: &pose.levels,
            up,
            rise: pose.transform.origin.y,
            pose: &pose,
            seconds: tick as f64 * Ticks::SECONDS_PER_TICK,
            eye,
            waders: &[],
            landings: &[],
            heads: &[],
        });
        let took = started.elapsed().as_secs_f64() * 1e3;
        spent += took;
        worst = worst.max(took);
        frames += 1;
        let seconds = (tick - hit) as f64 * Ticks::SECONDS_PER_TICK;
        if seconds >= next {
            next += every;
            report(&field, seconds, &pose, of);
        }
    }
    println!(
        "{frames} ticks, {:.2} ms each, {worst:.2} at worst",
        spent / frames.max(1) as f64
    );
}

/// How far each awake deck's water lies from the sim's, and its picture.
fn report(
    field: &FloodField,
    seconds: f64,
    pose: &Arc<sim::ship_pose::ShipPose>,
    of: &last_one_dry::sinking::plan::WaterOf,
) {
    let structure = of.layout.structure.as_ref().expect("a structure");
    for (index, deck, pool) in field.awake() {
        let (from, to) = pool.window;
        let mut picture = RgbImage::new((to - from) as u32 * SCALE, deck.wide as u32 * SCALE);
        let (mut holds, mut wants, mut apart, mut most) = (0.0f64, 0.0f64, 0.0f64, 0.0f32);
        let (mut fastest, mut both, mut missed, mut wild) = (0.0f32, 0, 0, 0);
        for j in 0..deck.wide {
            for i in from..to {
                let at = deck.at(i, j);
                let (h, target) = (pool.h[at], pool.target[at]);
                let [u, v] = pool.flow(deck, i, j);
                if pool.free(at) {
                    holds += h as f64;
                    wants += target as f64;
                    fastest = fastest.max(u.hypot(v));
                    if target > 0.05 {
                        both += 1;
                        missed += usize::from(h < SEEN);
                        apart += (h - target).abs() as f64;
                        most = most.max((h - target).abs());
                        wild += usize::from((h - target).abs() > 0.3);
                    }
                }
                let colour = if pool.bed[at].is_infinite() {
                    [40, 40, 40]
                } else if deck.columns[at].hole {
                    [90, 40, 90]
                } else if h < SEEN {
                    let damp = (pool.damp[at] * 60.0) as u8;
                    [180 - damp, 165 - damp, 140 - damp]
                } else {
                    let deep = (h / 1.5).sqrt().min(1.0);
                    let blue = [
                        150.0 - 140.0 * deep,
                        200.0 - 130.0 * deep,
                        235.0 - 80.0 * deep,
                    ];
                    blue.map(|b| (b + (255.0 - b) * pool.foam[at]) as u8)
                };
                let walls = (
                    deck.east[at].is_infinite() && deck.east[at] > 0.0,
                    deck.south[at].is_infinite() && deck.south[at] > 0.0,
                );
                for a in 0..SCALE {
                    for b in 0..SCALE {
                        let wall = (walls.0 && a == SCALE - 1) || (walls.1 && b == SCALE - 1);
                        let colour = if wall { [0, 0, 0] } else { colour };
                        let (x, y) = ((i - from) as u32 * SCALE + a, j as u32 * SCALE + b);
                        picture.put_pixel(x, y, Rgb(colour));
                    }
                }
            }
        }
        let name = &structure.cells[deck.cell].name;
        println!(
            "{seconds:6.1} s {name:>22} x {:.1} z {:.1} floor {:6.2} level {:6.2}: holds {:7.1} of {:7.1} m3, off {:.3} m (most {most:.2}, {wild} over 0.3), {missed} of {both} not reached, {fastest:.1} m/s",
            deck.x(from),
            deck.z(0),
            deck.floor,
            pose.levels[deck.cell],
            holds * 0.0625,
            wants * 0.0625,
            apart / both.max(1) as f64,
        );
        let _ = picture.save(format!("flood-out/{index:03}_{name}_{seconds:06.1}.png"));
    }
}
