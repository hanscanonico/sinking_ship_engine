//! Beside a shipped executable, since `CARGO_MANIFEST_DIR` points nowhere on another machine.
//! ```no_run
//! let models = shoal_paths::find("assets/models", shoal_paths::checkout!("/../../assets/models"));
//! ```
#![allow(clippy::disallowed_methods, reason = "a page's paths are made without")]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// scripts/package.ps1 sets `SHOAL_SHIPPED`: every file is then beside the executable.
const TO_SHIP: bool = option_env!("SHOAL_SHIPPED").is_some();

/// A path from the calling crate's folder, left out of a build to ship: it names its maker's.
#[macro_export]
macro_rules! checkout {
    ($rel:literal) => {
        const {
            match option_env!("SHOAL_SHIPPED") {
                Some(_) => "",
                None => concat!(env!("CARGO_MANIFEST_DIR"), $rel),
            }
        }
    };
}

fn exe_dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        std::env::current_exe()
            .ok()?
            .parent()
            .map(Path::to_path_buf)
    })
    .as_deref()
}

/// The executable's folder when an `assets` folder is beside it.
pub fn shipped() -> Option<&'static Path> {
    exe_dir().filter(|dir| TO_SHIP || dir.join("assets").is_dir())
}

/// `rel` beside the executable when it is there, else `source`; a page's files lie as a checkout's.
pub fn find(rel: impl AsRef<Path>, source: impl Into<PathBuf>) -> PathBuf {
    if cfg!(target_family = "wasm") {
        return Path::new("/").join(rel);
    }
    find_from(TO_SHIP, exe_dir(), rel.as_ref(), source.into())
}

/// Beside a [`shipped`] executable whether `rel` is there yet or not, else `source`.
pub fn made(rel: impl AsRef<Path>, source: impl Into<PathBuf>) -> PathBuf {
    if cfg!(target_family = "wasm") {
        return Path::new("/target").join(rel);
    }
    match shipped() {
        Some(dir) => dir.join(rel),
        None => source.into(),
    }
}

fn find_from(to_ship: bool, dir: Option<&Path>, rel: &Path, source: PathBuf) -> PathBuf {
    dir.map(|dir| dir.join(rel))
        .filter(|beside| to_ship || beside.exists())
        .unwrap_or(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beside_the_executable_first_then_the_source_tree() {
        let dir = Path::new(checkout!(""));
        let source = PathBuf::from("elsewhere/src");
        assert_eq!(
            find_from(false, Some(dir), Path::new("src"), source.clone()),
            dir.join("src")
        );
        assert_eq!(
            find_from(
                false,
                Some(dir),
                Path::new("no-such-folder"),
                source.clone()
            ),
            source
        );
        assert_eq!(
            find_from(false, None, Path::new("src"), source.clone()),
            source
        );
    }

    #[test]
    fn a_build_to_ship_names_the_place_beside_it_even_of_a_missing_file() {
        let dir = Path::new(checkout!(""));
        assert_eq!(
            find_from(true, Some(dir), Path::new("no-such-folder"), PathBuf::new()),
            dir.join("no-such-folder")
        );
    }

    #[test]
    fn a_test_binary_is_not_a_shipped_game() {
        // target/<profile>/deps holds no assets folder: everything comes from the checkout.
        assert!(shipped().is_none());
        let source = PathBuf::from("the/source/tree");
        assert_eq!(made("asset-cache", source.clone()), source);
        assert_eq!(find("data", source.clone()), source);
    }
}
