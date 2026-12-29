//! Threads, a clock and files: std's, and in a browser our own, under the same names (ADR 0604).

use std::path::Path;
#[cfg(target_family = "wasm")]
use std::sync::mpsc::TryRecvError;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

#[cfg(not(target_family = "wasm"))]
pub use std::{fs, thread, time};

#[cfg(any(test, target_family = "wasm"))]
pub mod heap;
#[cfg(target_family = "wasm")]
pub mod web;
#[cfg(target_family = "wasm")]
pub use web::{fs, thread};
#[cfg(target_family = "wasm")]
pub use web_time as time;

/// As [`Path::exists`], which knows no file of a browser's.
pub fn exists(path: impl AsRef<Path>) -> bool {
    fs::metadata(path).is_ok()
}

pub fn is_file(path: impl AsRef<Path>) -> bool {
    fs::metadata(path).is_ok_and(|found| found.is_file())
}

pub fn is_dir(path: impl AsRef<Path>) -> bool {
    fs::metadata(path).is_ok_and(|found| found.is_dir())
}

/// As [`Receiver::recv_timeout`], which asks std for the time.
pub fn received_within<T>(from: &Receiver<T>, most: Duration) -> Result<T, RecvTimeoutError> {
    #[cfg(not(target_family = "wasm"))]
    return from.recv_timeout(most);
    #[cfg(target_family = "wasm")]
    {
        let since = time::Instant::now();
        loop {
            match from.try_recv() {
                Ok(sent) => return Ok(sent),
                Err(TryRecvError::Disconnected) => return Err(RecvTimeoutError::Disconnected),
                Err(TryRecvError::Empty) if since.elapsed() >= most => {
                    return Err(RecvTimeoutError::Timeout)
                }
                Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(1)),
            }
        }
    }
}

/// Tells one run's files from another's; a browser runs one.
pub fn process_id() -> u32 {
    #[cfg(not(target_family = "wasm"))]
    return std::process::id();
    #[cfg(target_family = "wasm")]
    0
}

/// A line where whoever runs the game reads them: stderr, or the browser's console.
pub fn say(line: &str) {
    #[cfg(not(target_family = "wasm"))]
    {
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), "{line}");
    }
    #[cfg(target_family = "wasm")]
    web::js::say(line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_told_as_std_tells_it() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        for path in [here.to_path_buf(), here.join("Cargo.toml"), here.join("no")] {
            assert_eq!(exists(&path), path.exists(), "{path:?}");
            assert_eq!(is_file(&path), path.is_file(), "{path:?}");
            assert_eq!(is_dir(&path), path.is_dir(), "{path:?}");
        }
    }
}
