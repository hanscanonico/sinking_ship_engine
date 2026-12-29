//! `--studio FILE`: shots filmed as FILE is written, a line each, `SHOT FOLDER [S | S..S]…`.

use shoal_os::time::{Duration, Instant, SystemTime};
use std::collections::VecDeque;
use std::path::PathBuf;

/// It holds the GPU's memory and one of its places: left so long unasked, it ends.
const PATIENCE: Duration = Duration::from_secs(150);

pub struct Studio {
    file: PathBuf,
    read: Option<SystemTime>,
    asked: VecDeque<Asked>,
    /// Since it was first found with nothing asked.
    idle: Option<Instant>,
    /// The one being filmed.
    pub now: Option<Asked>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub shot: String,
    /// Under `--record`'s.
    pub folder: String,
    /// Seconds from and to; a still from and to the same.
    kept: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Take(Asked),
    Quit,
}

impl Asked {
    /// Its last second is past.
    pub fn is_shot(&self, seconds: f64) -> bool {
        !self.kept.is_empty() && self.kept.iter().all(|(_, to)| *to < seconds)
    }

    /// Whether the frame of `now` is one of its, the frame before it that of `was`.
    pub fn keeps(&self, was: f64, now: f64) -> bool {
        self.kept.is_empty()
            || (self.kept.iter())
                .any(|&(from, to)| (from..=to).contains(&now) || (was < from && now >= to))
    }
}

fn parse(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("");
        let mut words = line.split_whitespace();
        let Some(shot) = words.next() else {
            continue;
        };
        if shot == "quit" {
            lines.push(Line::Quit);
            continue;
        }
        let folder = words.next().unwrap_or(shot).to_string();
        let kept = words.filter_map(|word| {
            let (from, to) = word.split_once("..").unwrap_or((word, word));
            Some((from.parse().ok()?, to.parse().ok()?))
        });
        lines.push(Line::Take(Asked {
            shot: shot.to_string(),
            folder,
            kept: kept.collect(),
        }));
    }
    lines
}

impl Studio {
    pub fn new(file: &str) -> Studio {
        Studio {
            file: PathBuf::from(file),
            read: None,
            asked: VecDeque::new(),
            idle: None,
            now: None,
        }
    }

    /// What is asked for next; none asked for long enough, to quit.
    pub fn next(&mut self) -> Option<Line> {
        self.next_at(Instant::now())
    }

    /// The file read again if it was written since.
    fn next_at(&mut self, now: Instant) -> Option<Line> {
        let written = shoal_os::fs::metadata(&self.file).and_then(|m| m.modified());
        if let Ok(written) = written {
            if self.read != Some(written) {
                self.read = Some(written);
                let text = shoal_os::fs::read_to_string(&self.file).unwrap_or_default();
                for line in parse(&text) {
                    match line {
                        Line::Take(asked) => self.asked.push_back(asked),
                        Line::Quit => return Some(Line::Quit),
                    }
                }
            }
        }
        if let Some(asked) = self.asked.pop_front() {
            self.idle = None;
            return Some(Line::Take(asked));
        }
        let since = *self.idle.get_or_insert(now);
        (now.duration_since(since) > PATIENCE).then_some(Line::Quit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_asks_for_seconds_of_a_shot() {
        let lines = parse("# a try\nsteaming a 0 1.5 2..3 # dusk\n\ngone\nquit");
        let Line::Take(steaming) = &lines[0] else {
            panic!("{lines:?}");
        };
        assert_eq!(
            (steaming.shot.as_str(), steaming.folder.as_str()),
            ("steaming", "a")
        );
        assert!(steaming.keeps(-1.0, 0.0), "the frame it opens on");
        assert!(!steaming.keeps(0.0, 0.03));
        assert!(steaming.keeps(1.49, 1.52), "the first frame past 1.5 s");
        assert!(!steaming.keeps(1.52, 1.55));
        assert!(steaming.keeps(2.4, 2.43));
        assert!(!steaming.is_shot(2.9) && steaming.is_shot(3.1));
        let Line::Take(gone) = &lines[1] else {
            panic!("{lines:?}");
        };
        assert!(gone.keeps(4.0, 4.1) && !gone.is_shot(99.0), "all of it");
        assert_eq!(lines[2], Line::Quit);
    }

    #[test]
    fn a_file_is_read_again_once_it_is_written() {
        let file = std::env::temp_dir().join(format!("studio-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut studio = Studio::new(&file.to_string_lossy());
        assert_eq!(studio.next(), None, "no file yet");
        std::fs::write(&file, "a one\nb two").expect("written");
        let shot = |line: Option<Line>| match line {
            Some(Line::Take(asked)) => asked.shot,
            other => panic!("{other:?}"),
        };
        assert_eq!(shot(studio.next()), "a");
        assert_eq!(shot(studio.next()), "b");
        assert_eq!(studio.next(), None);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn left_long_enough_with_nothing_asked_it_ends() {
        let mut studio = Studio::new("no such file");
        let start = Instant::now();
        assert_eq!(studio.next_at(start), None);
        assert_eq!(studio.next_at(start + PATIENCE), None);
        let late = start + PATIENCE + Duration::from_secs(1);
        assert_eq!(studio.next_at(late), Some(Line::Quit));
    }
}
