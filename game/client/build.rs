//! The build's commit, for the menu's corner, the logs and the crash reports (ADR 0057):
//! `git rev-parse --short HEAD`, else `LAST_ONE_DRY_COMMIT`, else "unknown".

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let text = text.trim();
    (out.status.success() && !text.is_empty()).then(|| text.to_string())
}

fn main() {
    println!("cargo:rerun-if-env-changed=LAST_ONE_DRY_COMMIT");
    let commit = std::env::var("LAST_ONE_DRY_COMMIT")
        .ok()
        .filter(|c| !c.trim().is_empty())
        .or_else(|| git(&["rev-parse", "--short", "HEAD"]))
        .unwrap_or_else(|| "unknown".into());
    // Built again when HEAD moves (a commit, a checkout); a worktree's git dir is its own.
    if let Some(dir) = git(&["rev-parse", "--git-dir"]) {
        let dir = std::path::Path::new(&dir);
        for watched in [dir.join("HEAD"), dir.join("logs").join("HEAD")] {
            if watched.exists() {
                println!("cargo:rerun-if-changed={}", watched.display());
            }
        }
    }
    println!("cargo:rustc-env=LAST_ONE_DRY_COMMIT={commit}");
}
