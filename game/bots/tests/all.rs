//! Every test file of this folder as one binary, so the long tests run side by side (ADR 0071).

#[path = "bake.rs"]
mod bake;
#[path = "checks.rs"]
mod checks;
#[path = "copied_floors.rs"]
mod copied_floors;
#[path = "crowd.rs"]
mod crowd;
#[path = "crowd_parallel.rs"]
mod crowd_parallel;
#[path = "dump.rs"]
mod dump;
#[path = "parallel.rs"]
mod parallel;
#[path = "sink_variety.rs"]
mod sink_variety;
#[path = "watch.rs"]
mod watch;

use sim::match_config::MatchConfig;
use sim::sinking::must_sink::Choice;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Each on a thread of its own, the answers in order; a run's panic is the test's.
fn side_by_side<'a, T: Send>(runs: Vec<Box<dyn FnOnce() -> T + Send + 'a>>) -> Vec<T> {
    std::thread::scope(|scope| {
        let running: Vec<_> = runs.into_iter().map(|run| scope.spawn(run)).collect();
        running
            .into_iter()
            .map(|run| run.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    })
}

type Chosen = Mutex<BTreeMap<(String, u64), Arc<Choice>>>;

/// `bots::config`, her sinking baked by the first of her ship and seed and taken by the rest.
fn config(ship: &str, seed: u64, seats: usize) -> Arc<MatchConfig> {
    static CHOSEN: OnceLock<Chosen> = OnceLock::new();
    let config = bots::config(ship, seed, seats);
    if seats as i32 >= sim::crowd::FEWEST {
        return config;
    }

    let mut config = Arc::into_inner(config).expect("its only holder");
    let key = (ship.to_owned(), seed);
    let chosen = CHOSEN.get_or_init(Default::default);
    let kept = chosen
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&key)
        .cloned();
    match kept {
        Some(kept) => assert!(config.take_sinking(kept), "nothing under way yet"),
        None => {
            if let Some(baked) = config.sinking() {
                chosen
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(key, baked);
            }
        }
    }
    Arc::new(config)
}

/// A file left out of the list above would never run.
#[test]
fn every_test_file_is_in_a_test_binary() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let (listed, targets) = (include_str!("all.rs"), include_str!("../Cargo.toml"));
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&tests).expect("the tests folder") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.extension().is_some_and(|e| e == "rs") && name != "all.rs" {
            if !listed.contains(&format!("#[path = \"{name}\"]")) {
                missing.push(format!("tests/all.rs: {name}"));
            }
        } else if path.join("main.rs").is_file()
            && !targets.contains(&format!("path = \"tests/{name}/main.rs\""))
        {
            missing.push(format!("Cargo.toml's [[test]]: tests/{name}/main.rs"));
        }
    }
    assert!(missing.is_empty(), "test files no binary runs: {missing:?}");
}
