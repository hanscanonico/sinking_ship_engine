//! The folder they are kept in, a file a shader.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const UNUSED_DAYS: u64 = 30;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// All a compiler's answer depends on, hashed twice over: 128 bits, so two never meet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Key(String);

impl Key {
    pub(super) fn of(compiler: (u32, u32, u64), source: &[u8], args: &[Vec<u16>]) -> Key {
        let half = |salt: u8| {
            let mut h = DefaultHasher::new();
            (salt, compiler, source, args).hash(&mut h);
            h.finish()
        };
        Key(format!("{:016x}{:016x}", half(0), half(1)))
    }
}

pub(super) struct Folder(PathBuf);

impl Folder {
    /// Those unused for `UNUSED_DAYS` go: every change to a shader leaves its old ones behind.
    pub(super) fn open(at: PathBuf) -> std::io::Result<Folder> {
        std::fs::create_dir_all(&at)?;
        for file in std::fs::read_dir(&at)?.flatten() {
            if age(&file.path()).is_some_and(|age| age > DAY * UNUSED_DAYS as u32) {
                let _ = std::fs::remove_file(file.path());
            }
        }
        Ok(Folder(at))
    }

    fn path(&self, key: &Key) -> PathBuf {
        self.0.join(&key.0).with_extension("dxil")
    }

    /// None too when the file is cut short or altered: it is compiled and written again.
    pub(super) fn get(&self, key: &Key) -> Option<Vec<u8>> {
        let path = self.path(key);
        let mut file = std::fs::read(&path).ok()?;
        let shader = file.split_off(file.len().min(8));
        if file != sum(&shader) {
            return None;
        }
        if age(&path).is_some_and(|age| age > DAY) {
            let used = std::fs::File::options().write(true).open(&path);
            let _ = used.and_then(|file| file.set_modified(SystemTime::now()));
        }
        Some(shader)
    }

    /// Renamed into place, as another run may read or write the same one.
    pub(super) fn put(&self, key: &Key, shader: &[u8]) -> std::io::Result<()> {
        let thread = std::thread::current().id();
        let part = format!("{}.{}.{thread:?}.part", key.0, std::process::id());
        let part = self.0.join(part.replace(['(', ')'], ""));
        std::fs::write(&part, [&sum(shader)[..], shader].concat())?;
        std::fs::rename(&part, self.path(key)).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
    }
}

fn sum(shader: &[u8]) -> [u8; 8] {
    let mut h = DefaultHasher::new();
    shader.hash(&mut h);
    h.finish().to_le_bytes()
}

fn age(path: &Path) -> Option<Duration> {
    let written = std::fs::metadata(path).ok()?.modified().ok()?;
    SystemTime::now().duration_since(written).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> Folder {
        let at = std::env::temp_dir().join(format!("kept-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        Folder::open(at).unwrap()
    }

    #[test]
    fn a_key_is_the_compilers_the_sources_and_each_arguments() {
        let args = |of: &[&str]| -> Vec<Vec<u16>> {
            of.iter().map(|a| a.encode_utf16().collect()).collect()
        };
        let key = Key::of((1, 9, 5), b"fs", &args(&["-E", "main"]));
        assert_eq!(key, Key::of((1, 9, 5), b"fs", &args(&["-E", "main"])));
        assert_ne!(key, Key::of((1, 10, 5), b"fs", &args(&["-E", "main"])));
        assert_ne!(key, Key::of((1, 9, 5), b"vs", &args(&["-E", "main"])));
        assert_ne!(key, Key::of((1, 9, 5), b"fs", &args(&["-Em", "ain"])));
        assert_eq!(key.0.len(), 32);
    }

    #[test]
    fn a_shader_put_is_got_back_and_one_cut_short_or_altered_is_not() {
        let folder = folder("altered");
        let key = Key("a".into());
        assert_eq!(folder.get(&key), None);
        folder.put(&key, b"dxil").unwrap();
        assert_eq!(folder.get(&key).as_deref(), Some(&b"dxil"[..]));
        let whole = std::fs::read(folder.path(&key)).unwrap();
        for bad in [&whole[..whole.len() - 1], &whole[..3], b""] {
            std::fs::write(folder.path(&key), bad).unwrap();
            assert_eq!(folder.get(&key), None);
        }
        folder.put(&key, b"dxil").unwrap();
        assert_eq!(folder.get(&key).as_deref(), Some(&b"dxil"[..]));
        std::fs::remove_dir_all(&folder.0).unwrap();
    }

    #[test]
    fn those_long_unused_go_and_a_use_keeps_one() {
        let folder = folder("unused");
        let days_old = |key: &Key, days: u32| {
            let file = std::fs::File::options().write(true).open(folder.path(key));
            let then = SystemTime::now() - DAY * days;
            file.unwrap().set_modified(then).unwrap();
        };
        let (old, used) = (Key("old".into()), Key("used".into()));
        for key in [&old, &used] {
            folder.put(key, b"dxil").unwrap();
            days_old(key, UNUSED_DAYS as u32 + 1);
        }
        assert!(folder.get(&used).is_some());
        let again = Folder::open(folder.0.clone()).unwrap();
        assert!(again.get(&used).is_some() && again.get(&old).is_none());
        std::fs::remove_dir_all(&folder.0).unwrap();
    }
}
