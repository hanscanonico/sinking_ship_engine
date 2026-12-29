//! The files shipped, fetched as each is read; over them those written, some kept for next time.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, ErrorKind, Read as _, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::js;
use crate::time::{SystemTime, UNIX_EPOCH};

/// What is written under it is there at the next visit.
pub const KEPT: &str = "/home";

struct Shipped {
    len: u64,
    modified: u64,
    /// None for a source that is only known: its size and time tell a bake is of it.
    url: Option<String>,
}

#[derive(Default)]
struct Files {
    shipped: BTreeMap<String, Shipped>,
    written: BTreeMap<String, Arc<Vec<u8>>>,
    folders: BTreeSet<String>,
}

static FILES: Mutex<Option<Files>> = Mutex::new(None);

fn with<T>(work: impl FnOnce(&mut Files) -> T) -> T {
    let mut files: MutexGuard<'_, Option<Files>> =
        FILES.lock().unwrap_or_else(PoisonError::into_inner);
    work(files.get_or_insert_default())
}

/// A line a file: its path, size and time in ns, and where it is fetched, or nothing.
pub(super) fn begin(shipped: &str, kept: impl IntoIterator<Item = (String, Vec<u8>)>) {
    with(|files| {
        for line in shipped.lines() {
            let mut told = line.split('\t');
            let (Some(path), Some(len), Some(modified)) = (told.next(), told.next(), told.next())
            else {
                continue;
            };
            let file = Shipped {
                len: len.parse().unwrap_or(0),
                modified: modified.parse().unwrap_or(0),
                url: told
                    .next()
                    .filter(|url| !url.is_empty())
                    .map(str::to_string),
            };
            files.shipped.insert(path.to_string(), file);
            files.add_folders(path);
        }
        for (path, bytes) in kept {
            files.add_folders(&path);
            files.written.insert(path, Arc::new(bytes));
        }
    });
}

fn parent(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(parent, _)| parent)
}

impl Files {
    fn add_folders(&mut self, path: &str) {
        let mut at = path;
        while let Some(folder) = parent(at).filter(|folder| !folder.is_empty()) {
            if !self.folders.insert(folder.to_string()) {
                break;
            }
            at = folder;
        }
    }

    fn metadata(&self, name: &str) -> io::Result<Metadata> {
        if let Some(bytes) = self.written.get(name) {
            return Ok(Metadata {
                file: true,
                len: bytes.len() as u64,
                modified: 0,
            });
        }
        if let Some(file) = self.shipped.get(name) {
            return Ok(Metadata {
                file: true,
                len: file.len,
                modified: file.modified,
            });
        }
        if name.is_empty() || self.folders.contains(name) {
            return Ok(Metadata {
                file: false,
                len: 0,
                modified: 0,
            });
        }
        Err(ErrorKind::NotFound.into())
    }
}

/// From the root, `.` and `..` folded.
fn name(path: &Path) -> String {
    let mut names: Vec<String> = Vec::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                names.pop();
            }
            Component::Normal(name) => names.push(name.to_string_lossy().into_owned()),
            _ => {}
        }
    }
    names
        .iter()
        .fold(String::new(), |all, name| all + "/" + name)
}

fn is_kept(name: &str) -> bool {
    name.starts_with(KEPT) && !name.contains("/logs/")
}

pub struct Metadata {
    file: bool,
    len: u64,
    modified: u64,
}

impl Metadata {
    pub fn is_file(&self) -> bool {
        self.file
    }

    pub fn is_dir(&self) -> bool {
        !self.file
    }

    #[expect(clippy::len_without_is_empty, reason = "as std's")]
    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn modified(&self) -> io::Result<SystemTime> {
        Ok(UNIX_EPOCH + Duration::from_nanos(self.modified))
    }
}

pub fn metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
    let name = name(path.as_ref());
    with(|files| files.metadata(&name))
}

pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    let name = name(path.as_ref());
    with(|files| files.metadata(&name)).map(|_| PathBuf::from(name))
}

pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let name = name(path.as_ref());
    let (len, url) = with(|files| {
        if let Some(bytes) = files.written.get(&name) {
            return Ok(Err(Arc::clone(bytes)));
        }
        let file = files.shipped.get(&name).ok_or(ErrorKind::NotFound)?;
        let url = file.url.clone().ok_or(ErrorKind::NotFound)?;
        Ok::<_, ErrorKind>(Ok((file.len, url)))
    })?
    .map_or_else(
        |written| (Err(written), String::new()),
        |(len, url)| (Ok(len), url),
    );
    let len = match len {
        Ok(len) => usize::try_from(len).map_err(|_| ErrorKind::OutOfMemory)?,
        Err(written) => return Ok(written.to_vec()),
    };
    let sent = js::read(&url).ok_or_else(|| io::Error::other(format!("{url} was not fetched")))?;
    let mut bytes = Vec::with_capacity(len);
    let sent = sent.to_vec();
    lzma_rust2::LzmaReader::new_mem_limit(sent.as_slice(), u32::MAX, None)?
        .read_to_end(&mut bytes)?;
    if bytes.len() != len {
        return Err(io::Error::other(format!("{url} came short")));
    }
    Ok(bytes)
}

pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|_| ErrorKind::InvalidData.into())
}

pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    put(name(path.as_ref()), bytes.as_ref().to_vec());
    Ok(())
}

fn put(name: String, bytes: Vec<u8>) {
    if is_kept(&name) {
        js::keep(&name, &bytes);
    }
    with(|files| {
        files.add_folders(&name);
        files.written.insert(name, Arc::new(bytes));
    });
}

pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    let folder = name(path.as_ref());
    with(|files| {
        files.add_folders(&folder);
        files.folders.insert(folder);
    });
    Ok(())
}

pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    let name = name(path.as_ref());
    with(|files| files.written.remove(&name)).ok_or(ErrorKind::NotFound)?;
    if is_kept(&name) {
        js::forget(&name);
    }
    Ok(())
}

pub fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    let folder = name(path.as_ref());
    let under = folder.clone() + "/";
    let gone: Vec<String> = with(|files| {
        files
            .folders
            .retain(|f| *f != folder && !f.starts_with(&under));
        let under = files.written.keys().filter(|name| name.starts_with(&under));
        under.cloned().collect()
    });
    gone.iter().try_for_each(remove_file)
}

pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    let from = name(from.as_ref());
    let bytes = with(|files| files.written.remove(&from)).ok_or(ErrorKind::NotFound)?;
    if is_kept(&from) {
        js::forget(&from);
    }
    put(name(to.as_ref()), Arc::unwrap_or_clone(bytes));
    Ok(())
}

pub struct DirEntry(PathBuf);

impl DirEntry {
    pub fn path(&self) -> PathBuf {
        self.0.clone()
    }

    pub fn file_name(&self) -> std::ffi::OsString {
        self.0.file_name().unwrap_or_default().to_owned()
    }

    pub fn metadata(&self) -> io::Result<Metadata> {
        metadata(&self.0)
    }
}

pub type ReadDir = std::vec::IntoIter<io::Result<DirEntry>>;

pub fn read_dir(path: impl AsRef<Path>) -> io::Result<ReadDir> {
    let folder = name(path.as_ref());
    with(|files| {
        if files.metadata(&folder)?.file {
            return Err(ErrorKind::NotADirectory.into());
        }
        let all = files.shipped.keys().chain(files.written.keys());
        let found: BTreeSet<&String> = all
            .chain(&files.folders)
            .filter(|name| parent(name) == Some(folder.as_str()))
            .collect();
        let entries: Vec<_> = found
            .into_iter()
            .map(|name| Ok(DirEntry(PathBuf::from(name))))
            .collect();
        Ok(entries.into_iter())
    })
}

/// Written only, and whole at each write: what is written this way here is short.
pub struct File(String);

impl File {
    pub fn create(path: impl AsRef<Path>) -> io::Result<File> {
        let name = name(path.as_ref());
        with(|files| {
            files.add_folders(&name);
            files.written.insert(name.clone(), Arc::default());
        });
        Ok(File(name))
    }

    pub fn sync_all(&self) -> io::Result<()> {
        Ok(())
    }
}

impl Write for File {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        with(|files| {
            let file = files.written.get_mut(&self.0).ok_or(ErrorKind::NotFound)?;
            Arc::make_mut(file).extend_from_slice(bytes);
            Ok(bytes.len())
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
