//! At most one GPU process at a time (ADR 0070): a dev build takes a lock that is machine-wide
//! before it opens a window, so a second game, `looks.py` or a sub-agent's playtest fails at
//! once instead of sharing the GPU. The OS drops the lock when the process ends, crash included.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::sync::OnceLock;

/// Held for the process's life: the lock goes with the handle.
static HELD: OnceLock<File> = OnceLock::new();

/// Takes the GPU, or ends the process (exit 3) naming who has it. `SHOAL_GPU_LOCK=0` skips it.
pub fn take() {
    if std::env::var("SHOAL_GPU_LOCK").is_ok_and(|v| v == "0") {
        return;
    }
    let temp = std::env::temp_dir();
    let given: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let who = format!(
        "pid {} since {started} (unix s) in {}: {given:?}",
        std::process::id(),
        cwd.display()
    );
    let lock = temp.join("last_one_dry.gpu.lock");
    match lock_at(&lock, &temp.join("last_one_dry.gpu.holder"), &who) {
        Ok(file) => {
            let _ = HELD.set(file);
        }
        Err(Taken::By(holder)) => {
            let text = format!(
                "another Last One Dry holds the GPU (at most one GPU process at a time): {holder}"
            );
            log::error!("{text}");
            eprintln!("{text}");
            std::process::exit(3)
        }
        Err(Taken::Unknown(e)) => {
            log::warn!("GPU lock {}: {e}; going on without it", lock.display());
        }
    }
}

/// Why the lock was not taken.
#[derive(Debug)]
enum Taken {
    /// Someone holds it: what they wrote beside it.
    By(String),
    /// It could not be tried.
    Unknown(std::io::Error),
}

/// Takes the lock at `lock` and writes `who` to `holder` (a locked file cannot be read on
/// Windows, so who holds it is written beside it).
fn lock_at(lock: &Path, holder: &Path, who: &str) -> Result<File, Taken> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock)
        .map_err(Taken::Unknown)?;
    match file.try_lock() {
        Ok(()) => {
            let _ = std::fs::write(holder, format!("{who}\n"));
            Ok(file)
        }
        Err(TryLockError::WouldBlock) => {
            let read = std::fs::read_to_string(holder).unwrap_or_default();
            Err(Taken::By(read.trim().to_string()))
        }
        Err(TryLockError::Error(e)) => Err(Taken::Unknown(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_taker_is_told_who_holds_it_until_the_first_lets_go() {
        let dir = std::env::temp_dir().join(format!("gpu_lock_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (lock, holder) = (dir.join("gpu.lock"), dir.join("gpu.holder"));
        let first = lock_at(&lock, &holder, "first").expect("a free lock is taken");
        match lock_at(&lock, &holder, "second") {
            Err(Taken::By(who)) => assert_eq!(who, "first"),
            other => panic!("a held lock was not refused: {other:?}"),
        }
        drop(first);
        lock_at(&lock, &holder, "second").expect("a lock let go is taken again");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
