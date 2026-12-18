//! The `log` macros into this run's file in the settings' `logs/`, and stderr in dev (ADR 0058).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

/// Runs whose logs are kept, this one's among them.
pub const KEPT: usize = 5;
pub const FOLDER: &str = "logs";
/// As in `last_one_dry-2026-12-09_14-05-03-1234.log`.
const PREFIX: &str = "last_one_dry-";
const SUFFIX: &str = ".log";

static CURRENT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// This run's file, once [`start`] made it.
pub fn current() -> Option<&'static Path> {
    CURRENT.get().map(PathBuf::as_path)
}

/// Crates whose `info` is logged; the rest (wgpu, naga, winit) only from `warn`.
const OURS: [&str; 7] = [
    "last_one_dry",
    "shell",
    "sound",
    "sim",
    "bots",
    "drawing",
    "shoal_",
];

struct FileLog {
    file: Option<Mutex<std::fs::File>>,
    echo: bool,
    started: Instant,
}

fn ours(target: &str) -> bool {
    let krate = target.split("::").next().unwrap_or(target);
    OURS.iter()
        .any(|ours| krate == *ours || (ours.ends_with('_') && krate.starts_with(ours)))
}

impl log::Log for FileLog {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        let most = if ours(metadata.target()) {
            log::Level::Info
        } else {
            log::Level::Warn
        };
        metadata.level() <= most
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let at = self.started.elapsed().as_secs_f64();
        let target = record.target();
        let from = if ours(target) {
            String::new()
        } else {
            format!("{target}: ")
        };
        let line = format!("{at:9.3} {:5} {from}{}", record.level(), record.args());
        if self.echo {
            let _ = writeln!(std::io::stderr(), "{line}");
        }
        if let Some(file) = &self.file {
            let mut file = file.lock().unwrap_or_else(|e| e.into_inner());
            let _ = writeln!(file, "{line}");
        }
    }

    fn flush(&self) {}
}

fn name_of(at: shell::replays::Stamp, pid: u32) -> String {
    format!(
        "{PREFIX}{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{pid}{SUFFIX}",
        at.year, at.month, at.day, at.hour, at.minute, at.second
    )
}

/// Logs past the newest `keep` deleted (their names sort by when).
pub fn prune(folder: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut logs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(PREFIX) && name.ends_with(SUFFIX))
        })
        .collect();
    logs.sort();
    let over = logs.len().saturating_sub(keep);
    for old in &logs[..over] {
        let _ = std::fs::remove_file(old);
    }
}

/// Where the file cannot be made, the log goes on to stderr alone.
pub fn start(settings: &Path, echo: bool) -> Option<PathBuf> {
    let folder = settings.join(FOLDER);
    let file = std::fs::create_dir_all(&folder).ok().and_then(|()| {
        prune(&folder, KEPT - 1);
        let at = shell::replays::Stamp::of_unix(
            shell::replays::unix_now(),
            crate::flow::utc_offset_seconds(),
        );
        let path = folder.join(name_of(at, std::process::id()));
        std::fs::File::create(&path).ok().map(|file| (path, file))
    });
    let (path, file) = file.unzip();
    if let Some(path) = &path {
        let _ = CURRENT.set(path.clone());
    }
    let logger = FileLog {
        file: file.map(Mutex::new),
        echo,
        started: crate::STARTED.get().copied().unwrap_or_else(Instant::now),
    };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_logs_are_kept_and_nothing_else_is_touched() {
        let folder = std::env::temp_dir().join(format!("last_one_dry-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let names: Vec<String> = (1..=7)
            .map(|day| {
                let at = shell::replays::Stamp::of_unix(1_765_022_400 + day * 86_400, 0);
                name_of(at, 7)
            })
            .collect();
        for name in names.iter().chain(["notes.txt".to_string()].iter()) {
            std::fs::write(folder.join(name), "").unwrap();
        }
        prune(&folder, 3);
        let mut left: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        let mut wanted = names[4..].to_vec();
        wanted.push("notes.txt".into());
        assert_eq!(left, wanted);
        assert!(names[0].starts_with("last_one_dry-2025-12-07_12-00-00-7"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_engines_dependencies_speak_only_of_trouble() {
        assert!(ours("last_one_dry::match_loop"));
        assert!(ours("shoal_render::frame"));
        assert!(ours("sim"));
        assert!(!ours("wgpu_core::device"));
        assert!(!ours("naga"));
        assert!(!ours("simple_logger"));
    }
}
