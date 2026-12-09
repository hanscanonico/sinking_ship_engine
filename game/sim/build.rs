//! The build a replay records (ADR 0057): the sim's version and, where git answers, the commit
//! it was built from. Without git, or outside a clone, the version alone.

use std::path::Path;
use std::process::Command;

/// What git says to some words, trimmed; `None` where it cannot answer.
fn git(words: &[&str]) -> Option<String> {
    let output = Command::new("git").args(words).output().ok()?;
    let said = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (output.status.success() && !said.is_empty()).then_some(said)
}

fn main() {
    let version = env!("CARGO_PKG_VERSION");
    let build = match git(&["rev-parse", "--short=9", "HEAD"]) {
        Some(commit) => format!("{version}+{commit}"),
        None => version.to_string(),
    };
    println!("cargo:rustc-env=SIM_BUILD={build}");
    println!("cargo:rerun-if-changed=build.rs");

    // Built again when HEAD moves: a missing path would build it every time, so only those there.
    let mut watched = vec!["HEAD".to_string(), "packed-refs".to_string()];
    watched.extend(git(&["symbolic-ref", "-q", "HEAD"]));
    for name in watched {
        if let Some(path) = git(&["rev-parse", "--git-path", &name]) {
            if Path::new(&path).exists() {
                println!("cargo:rerun-if-changed={path}");
            }
        }
    }
}
