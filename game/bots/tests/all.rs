//! Every test file of this folder as one binary (ADR 0071): its few long tests run side by side
//! instead of one binary after another. A file left out of the list below never runs: the last
//! test says so.

#[path = "bake.rs"]
mod bake;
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

/// Every `.rs` file of this folder is listed above, and every folder with a `main.rs` is a test
/// target of Cargo.toml's own: a test file is never left out of the run.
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
