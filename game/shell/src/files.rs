//! The player's files written whole or not at all (ADR 0058), and never over one that did not read.

use serde_json::{Map, Value};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

fn temp_beside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", shoal_os::process_id()));
    path.with_file_name(name)
}

/// Where a file that does not read is put, over one put there before.
pub fn aside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".damaged");
    path.with_file_name(name)
}

/// None where there is no file, or one that does not read: put aside, or the next save is over it.
pub fn read_saved(path: &Path) -> Option<Map<String, Value>> {
    let why = match shoal_os::fs::read(path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(Value::Object(saved)) => return Some(saved),
            Ok(_) => "no JSON object".to_string(),
            Err(why) => why.to_string(),
        },
        Err(why) if why.kind() == ErrorKind::NotFound => return None,
        Err(why) => why.to_string(),
    };
    let aside = aside(path);
    match shoal_os::fs::rename(path, &aside) {
        Ok(()) => log::warn!(
            "{}: {why}; put aside as {}",
            path.display(),
            aside.display()
        ),
        Err(kept) => log::warn!("{}: {why}; not put aside: {kept}", path.display()),
    }
    None
}

/// Written to a file beside it, flushed to the disk, then renamed over it.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
        shoal_os::fs::create_dir_all(folder)?;
    }
    let temp = temp_beside(path);
    let written = (|| {
        let mut file = shoal_os::fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        shoal_os::fs::rename(&temp, path)
    })();
    if written.is_err() {
        let _ = shoal_os::fs::remove_file(&temp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_replaced_whole_and_nothing_is_left_beside_it() {
        let folder = std::env::temp_dir().join(format!("shell-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let path = folder.join("deep").join("settings.json");
        write_whole(&path, b"first").unwrap();
        write_whole(&path, b"second, longer").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"second, longer");
        let beside: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(beside.len(), 1, "{beside:?}");
        assert!(write_whole(&folder, b"a folder is no file").is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_file_that_does_not_read_is_put_aside_before_one_is_saved_over_it() {
        let folder = std::env::temp_dir().join(format!("shell-aside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let path = folder.join("logbook.json");
        assert_eq!(read_saved(&path), None);
        assert!(!aside(&path).exists(), "none there, none put aside");
        write_whole(&path, br#"{"matches": 3}"#).unwrap();
        assert_eq!(read_saved(&path).expect("it reads")["matches"], 3);
        assert!(path.exists());
        for damaged in [&b"{\"matches\": 3"[..], b"[3]", b"\xff\xfe"] {
            write_whole(&path, damaged).unwrap();
            assert_eq!(read_saved(&path), None);
            assert!(!path.exists());
            assert_eq!(std::fs::read(aside(&path)).unwrap(), damaged);
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
}
