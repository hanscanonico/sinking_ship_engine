//! `--ship titanic [--scenario NAME] --seeds 1..200 --most 0.4`: exit 1 past `most` (ADR 0146).

use std::collections::BTreeMap;

use bots::sink_variety::{census, top_share};
use shoal_jobs::JobPool;

fn main() {
    shoal_jobs::give_way();
    let mut ship = "titanic".to_string();
    let mut seeds = 1..=200i64;
    let mut most = 0.4;
    let mut setting = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().unwrap_or_else(|| panic!("{arg} wants a value"));
        match arg.as_str() {
            "--ship" => ship = value,
            "--seeds" => {
                let (from, to) = value.split_once("..").expect("seeds as FROM..TO");
                seeds = from.parse().expect("a seed")..=to.parse().expect("a seed");
            }
            "--most" => most = value.parse().expect("a share"),
            "--scenario" => setting = Some(value),
            _ => panic!("unknown switch {arg}"),
        }
    }

    let threads = std::thread::available_parallelism().map_or(4, |count| count.get());
    let seeds: Vec<i64> = seeds.collect();
    let found = census(&ship, setting.as_deref(), &seeds, &JobPool::new(threads));
    for (seed, sinking) in seeds.iter().zip(&found) {
        let parted = sinking.parted.iter();
        let parted: String = parted
            .map(|(spot, at)| format!("  {spot} {at:.0} s"))
            .collect();
        println!("seed {seed:>4}: {}{parted}", sinking.line());
    }

    let total = found.len() as f64;
    let mut ways: BTreeMap<String, usize> = BTreeMap::new();
    let mut paces: BTreeMap<&str, usize> = BTreeMap::new();
    let mut fallbacks: BTreeMap<&str, usize> = BTreeMap::new();
    let mut spots: BTreeMap<&str, usize> = BTreeMap::new();
    for sinking in &found {
        *ways.entry(sinking.told()).or_default() += 1;
        *paces.entry(sinking.pace()).or_default() += 1;
        *fallbacks.entry(sinking.origin()).or_default() += 1;
        for (spot, _) in &sinking.parted {
            *spots.entry(spot).or_default() += 1;
        }
    }

    let mut gones: Vec<f64> = found.iter().map(|sinking| sinking.gone_at).collect();
    gones.sort_by(f64::total_cmp);
    let median = gones.get(gones.len() / 2).copied().unwrap_or(0.0);
    let (lowest, highest) = (gones[0], gones[gones.len() - 1]);
    println!(
        "\n{ship} {}, {} seeds; gone {lowest:.0}…{highest:.0} s, median {median:.0}",
        setting.as_deref().unwrap_or("open sea"),
        found.len()
    );
    for (way, count) in &ways {
        println!(
            "  {:<18} {:>4}  {:>5.1}%",
            way,
            count,
            100.0 * *count as f64 / total
        );
    }
    for (title, counts) in [
        ("pace", &paces),
        ("chosen by", &fallbacks),
        ("parted at", &spots),
    ] {
        println!("{title}:");
        for (name, count) in counts {
            println!(
                "  {name:<18} {count:>4}  {:>5.1}%",
                100.0 * *count as f64 / total
            );
        }
    }

    let broke = found.iter().filter(|sinking| sinking.broke).count();
    println!("broke up: {broke} ({:.1}%)", 100.0 * broke as f64 / total);

    let top = top_share(&found);
    if top > most {
        println!(
            "variety: FAILED, one way takes {:.0}% (most {:.0}%)",
            top * 100.0,
            most * 100.0
        );
        std::process::exit(1);
    }
    println!("variety: OK, no way over {:.0}%", most * 100.0);
}
