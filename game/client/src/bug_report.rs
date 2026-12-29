//! The bug report (ADR 0205): F8 writes the frame, the words, the match and the log.

use crate::written_off::WrittenOff;
use std::path::{Path, PathBuf};

use crate::ui_look::{UiLook, FIELD, FIELD_BORDER, LIT, MUTED, PAPER};
use shoal_app::KeyCode;
use shoal_ui::{Rect, TextStyle, Ui, VAlign, Vec2};

pub const FOLDER: &str = "reports";
pub const KEY: KeyCode = KeyCode::F8;
const SHOT: &str = "shot.png";
pub(crate) const LOG_LINES: usize = 300;
const MOST_TYPED: usize = 8000;
/// Seconds the line saying where it went stays.
const TOLD_FOR: f64 = 6.0;
const KEYS: &str = "Enter saves · Shift+Enter a new line · Esc drops it";

pub(crate) struct Open {
    pub(crate) text: String,
    pub(crate) folder: PathBuf,
    /// Written beside the words as they are saved.
    pub(crate) context: String,
    /// The frame as it was seen, HUD and all, is taken this frame.
    pub(crate) shot_due: bool,
    pub(crate) paused_it: bool,
}

#[derive(Default)]
pub struct BugReport {
    pub(crate) open: Option<Open>,
    pub(crate) told: Option<(f64, String)>,
    pub(crate) writing: WrittenOff,
}

/// What the overlay draws of it.
pub struct Panel {
    /// `None` once closed, its line still told.
    pub text: Option<String>,
    pub told: Option<String>,
}

impl BugReport {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn shot_due(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.shot_due)
    }

    /// On a page, where no frame's pixels can be waited for: its words alone.
    #[cfg(target_family = "wasm")]
    pub fn took_none(&mut self) {
        if let Some(open) = &mut self.open {
            open.shot_due = false;
        }
    }

    /// RGBA8, the frame shown as it was opened.
    pub fn took(&mut self, px: Vec<u8>, w: u32, h: u32) {
        let Some(open) = &mut self.open else {
            return;
        };
        open.shot_due = false;
        let path = open.folder.join(SHOT);
        self.writing.start(move || {
            if let Err(why) = image::save_buffer(&path, &px, w, h, image::ExtendedColorType::Rgba8)
            {
                log::warn!("bug report: {}: {why}", path.display());
            }
        });
    }

    pub fn panel(&self, now: f64) -> Option<Panel> {
        let told = self
            .told
            .as_ref()
            .filter(|(at, _)| now - at < TOLD_FOR)
            .map(|(_, line)| line.clone());
        let text = self
            .open
            .as_ref()
            .filter(|open| !open.shot_due)
            .map(|open| open.text.clone());
        (text.is_some() || told.is_some()).then_some(Panel { text, told })
    }
}

/// `text` as typed this frame: Backspace first, then the characters, then a new line asked.
pub(crate) fn edited(text: &mut String, typed: &str, backspace: bool, new_line: bool) {
    if backspace {
        text.pop();
    }
    for c in typed.chars().filter(|c| !c.is_control()) {
        if text.len() < MOST_TYPED {
            text.push(c);
        }
    }
    if new_line && text.len() < MOST_TYPED {
        text.push('\n');
    }
}

/// The last `n` lines of `log`.
pub(crate) fn tail(log: &str, n: usize) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let mut kept = lines[lines.len().saturating_sub(n)..].join("\n");
    kept.push('\n');
    kept
}

/// `reports/2026-12-18_14-05-03`, or `-2` and on after it where one was made that second.
pub(crate) fn folder_for(reports: &Path, at: shell::replays::Stamp) -> PathBuf {
    let name = format!(
        "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        at.year, at.month, at.day, at.hour, at.minute, at.second
    );
    let mut folder = reports.join(&name);
    for n in 2..100 {
        if !shoal_os::exists(&folder) {
            break;
        }
        folder = reports.join(format!("{name}-{n}"));
    }
    folder
}

/// Forward slashes, so a line pasted into Git Bash finds it.
pub(crate) fn slashed(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// The words first, the frame under them, then where the game stood and how to stand there again.
pub(crate) fn written(text: &str, context: &str, folder: &Path) -> String {
    let said = if text.trim().is_empty() {
        "(nothing typed)"
    } else {
        text.trim_end()
    };
    let frame = if shoal_os::exists(folder.join(SHOT)) {
        format!("![The frame as it was seen]({SHOT})\n\n")
    } else {
        "(no frame was kept)\n\n".to_string()
    };
    let mut files = String::new();
    for (name, what) in [
        (SHOT, "the frame as it was seen, HUD and all"),
        ("match.replay", "the match up to the report"),
        ("log.txt", "the last lines of the game's log"),
    ] {
        if shoal_os::exists(folder.join(name)) {
            files.push_str(&format!("- [`{name}`]({name}): {what}\n"));
        }
    }
    let replay = slashed(&folder.join("match.replay"));
    let context = context.replace("{replay}", &replay);
    format!("# Bug report\n\n{said}\n\n{frame}## Where\n\n{context}\n## Files\n\n{files}")
}

/// Over everything: the words being typed, or the line saying where they went.
pub fn draw(ui: &mut Ui, look: &UiLook, panel: &Panel) {
    let screen = ui.screen();
    if let Some(text) = &panel.text {
        ui.rect(screen, shoal_ui::Color::rgba(0, 0, 0, 120), 0.0);
        let w = (screen.w - 80.0).min(860.0);
        let plate = Rect::new((screen.w - w) * 0.5, 60.0, w, (screen.h - 120.0).min(520.0));
        ui.rect(plate, crate::ui_look::PLATE.with_alpha(0.96), 6.0);
        ui.rect_border(plate, FIELD_BORDER, 6.0, 1.5);
        let inside = plate.inset(22.0);
        let title = look.heading(24.0);
        ui.text(inside.min(), "Bug report: what went wrong?", &title);
        let small = TextStyle::new(look.serif, 15.0, MUTED);
        let said = "The frame as it was, the match so far and the log go with it.";
        ui.text(Vec2::new(inside.x, inside.y + 34.0), said, &small);
        let field = Rect::new(inside.x, inside.y + 64.0, inside.w, inside.h - 100.0);
        ui.rect(field, FIELD, 4.0);
        ui.rect_border(field, FIELD_BORDER, 4.0, 1.0);
        let words = look.menu(18.0).color(PAPER);
        let area = field.inset(12.0);
        // The newest lines kept in sight: the field shows its text's end.
        let caret = format!("{text}|");
        ui.clip(area, |ui| {
            let high = ui.measure(&caret, &words, Some(area.w)).y;
            let top = Rect::new(area.x, area.y.min(area.bottom() - high), area.w, high);
            ui.text_in(top, &caret, &words, VAlign::Top);
        });
        let keys = TextStyle::new(look.serif, 16.0, LIT);
        ui.text(Vec2::new(inside.x, plate.bottom() - 40.0), KEYS, &keys);
    }
    if let Some(told) = &panel.told {
        crate::hud::draw_note(ui, look, told);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_adds_takes_back_and_breaks_lines() {
        let mut text = String::new();
        edited(&mut text, "the sea", false, false);
        edited(&mut text, "\r", false, true);
        assert_eq!(text, "the sea\n");
        edited(&mut text, "x", false, false);
        edited(&mut text, "y", true, false);
        assert_eq!(text, "the sea\ny");
        let mut long = "a".repeat(MOST_TYPED);
        edited(&mut long, "b", false, true);
        assert_eq!(long.len(), MOST_TYPED);
    }

    #[test]
    fn the_log_keeps_its_last_lines() {
        assert_eq!(tail("a\nb\nc\n", 2), "b\nc\n");
        assert_eq!(tail("a", 5), "a\n");
    }

    #[test]
    fn a_second_report_in_one_second_goes_beside_the_first() {
        let reports = std::env::temp_dir().join(format!("lod_reports_{}", std::process::id()));
        let at = shell::replays::Stamp::of_unix(1_765_022_400, 0);
        let first = folder_for(&reports, at);
        assert!(
            first.ends_with("2025-12-06_12-00-00"),
            "{}",
            first.display()
        );
        std::fs::create_dir_all(&first).unwrap();
        let second = folder_for(&reports, at);
        assert!(second.ends_with("2025-12-06_12-00-00-2"));
        let _ = std::fs::remove_dir_all(reports);
    }

    #[test]
    fn the_report_says_the_words_where_and_the_files_there() {
        let folder = std::env::temp_dir().join(format!("lod_report_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("shot.png"), b"").unwrap();
        let context = "- match: played\nreplay_check -- \"{replay}\"\n";
        let report = written("  her rail floats\n", context, &folder);
        assert!(report.starts_with(
            "# Bug report\n\n  her rail floats\n\n![The frame as it was seen](shot.png)\n\n## Where"
        ));
        assert!(report.contains(&slashed(&folder.join("match.replay"))));
        assert!(report.contains("- [`shot.png`](shot.png): "));
        assert!(!report.contains("`log.txt`"), "only what is there");
        assert!(written(" ", "", &folder).contains("(nothing typed)"));
        std::fs::remove_file(folder.join("shot.png")).unwrap();
        let shotless = written("x", "", &folder);
        assert!(shotless.contains("(no frame was kept)") && !shotless.contains("]("));
        let _ = std::fs::remove_dir_all(folder);
    }
}
