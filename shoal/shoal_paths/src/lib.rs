//! Where a game's files are: beside its executable when it was shipped with them, else in the
//! source tree it was built from.
//!
//! A checkout reads its files through `env!("CARGO_MANIFEST_DIR")`-relative paths, which point
//! nowhere on another machine. A shipped game keeps them beside its executable instead, in the
//! same layout under that folder (`data/`, `assets/`, `asset-cache/`):
//!
//! ```no_run
//! let models = shoal_paths::find(
//!     "assets/models",
//!     concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/models"),
//! );
//! ```

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder the running executable is in.
pub fn exe_dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        std::env::current_exe()
            .ok()?
            .parent()
            .map(Path::to_path_buf)
    })
    .as_deref()
}

/// The executable's folder when it is a shipped game's: one with an `assets` folder beside it.
pub fn shipped() -> Option<&'static Path> {
    exe_dir().filter(|dir| dir.join("assets").is_dir())
}

/// `rel` beside the executable when it is there, else `source` (in the tree it was built from).
pub fn find(rel: impl AsRef<Path>, source: impl Into<PathBuf>) -> PathBuf {
    find_from(exe_dir(), rel.as_ref(), source.into())
}

/// Where a game makes `rel` (a cache): beside the executable of a shipped game ([`shipped`]),
/// whether it is there yet or not, else `source`.
pub fn made(rel: impl AsRef<Path>, source: impl Into<PathBuf>) -> PathBuf {
    match shipped() {
        Some(dir) => dir.join(rel),
        None => source.into(),
    }
}

fn find_from(dir: Option<&Path>, rel: &Path, source: PathBuf) -> PathBuf {
    dir.map(|dir| dir.join(rel))
        .filter(|beside| beside.exists())
        .unwrap_or(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beside_the_executable_first_then_the_source_tree() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let source = PathBuf::from("elsewhere/src");
        assert_eq!(
            find_from(Some(dir), Path::new("src"), source.clone()),
            dir.join("src")
        );
        assert_eq!(
            find_from(Some(dir), Path::new("no-such-folder"), source.clone()),
            source
        );
        assert_eq!(find_from(None, Path::new("src"), source.clone()), source);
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
