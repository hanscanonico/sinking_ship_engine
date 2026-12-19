//! The bug report (ADR 0205): F8 writes the frame, the words, the match and the log.

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use crate::match_loop::Control;
use crate::play::Play;
use crate::ui_look::{UiLook, FIELD, FIELD_BORDER, LIT, MUTED, PAPER};
use shoal_app::{Ctx, Input, KeyCode};
use shoal_ui::{Rect, TextStyle, Ui, VAlign, Vec2};

pub const FOLDER: &str = "reports";
pub const KEY: KeyCode = KeyCode::F8;
const SHOT: &str = "shot.png";
const LOG_LINES: usize = 300;
const MOST_TYPED: usize = 8000;
/// Seconds the line saying where it went stays.
const TOLD_FOR: f64 = 6.0;
const KEYS: &str = "Enter saves · Shift+Enter a new line · Esc drops it";

struct Open {
    text: String,
    folder: PathBuf,
    /// Written beside the words as they are saved.
    context: String,
    /// The frame as it was seen, HUD and all, is taken this frame.
    shot_due: bool,
    paused_it: bool,
    grabbed: bool,
}

#[derive(Default)]
pub struct BugReport {
    open: Option<Open>,
    told: Option<(f64, String)>,
    writing: Vec<JoinHandle<()>>,
}

impl Drop for BugReport {
    fn drop(&mut self) {
        self.join();
    }
}

/// What the overlay draws of it.
pub struct Panel {
    /// `None` once closed, its line still told.
    pub text: Option<String>,
    pub told: Option<String>,
}

impl BugReport {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn shot_due(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.shot_due)
    }

    /// RGBA8, the frame shown as it was opened.
    pub fn took(&mut self, px: Vec<u8>, w: u32, h: u32) {
        let Some(open) = &mut self.open else {
            return;
        };
        open.shot_due = false;
        let path = open.folder.join(SHOT);
        self.write(move || {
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

    fn write(&mut self, work: impl FnOnce() + Send + 'static) {
        self.writing.retain(|writing| !writing.is_finished());
        self.writing.push(std::thread::spawn(work));
    }

    fn join(&mut self) {
        for writing in self.writing.drain(..) {
            let _ = writing.join();
        }
    }
}

/// `text` as typed this frame: Backspace first, then the characters, then a new line asked.
fn edited(text: &mut String, typed: &str, backspace: bool, new_line: bool) {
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
fn tail(log: &str, n: usize) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let mut kept = lines[lines.len().saturating_sub(n)..].join("\n");
    kept.push('\n');
    kept
}

/// `reports/2026-12-18_14-05-03`, or `-2` and on after it where one was made that second.
fn folder_for(reports: &Path, at: shell::replays::Stamp) -> PathBuf {
    let name = format!(
        "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        at.year, at.month, at.day, at.hour, at.minute, at.second
    );
    let mut folder = reports.join(&name);
    for n in 2..100 {
        if !folder.exists() {
            break;
        }
        folder = reports.join(format!("{name}-{n}"));
    }
    folder
}

/// Forward slashes, so a line pasted into Git Bash finds it.
fn slashed(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// The words first, the frame under them, then where the game stood and how to stand there again.
fn written(text: &str, context: &str, folder: &Path) -> String {
    let said = if text.trim().is_empty() {
        "(nothing typed)"
    } else {
        text.trim_end()
    };
    let frame = if folder.join(SHOT).exists() {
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
        if folder.join(name).exists() {
            files.push_str(&format!("- [`{name}`]({name}): {what}\n"));
        }
    }
    let replay = slashed(&folder.join("match.replay"));
    let context = context.replace("{replay}", &replay);
    format!("# Bug report\n\n{said}\n\n{frame}## Where\n\n{context}\n## Files\n\n{files}")
}

impl Play {
    /// Before the frame hears its input: true while the report takes it (and on the frame it closes).
    pub(crate) fn report_keys(&mut self, ctx: &mut Ctx, input: &Input) -> bool {
        if self.report.is_open() {
            self.report_typed(ctx, input);
            return true;
        }
        if !input.pressed(KEY) || self.report_key_taken() {
            return false;
        }
        self.open_report(ctx);
        true
    }

    /// Bound to an action, or a key's row waiting for one: F8 is not the report's then.
    fn report_key_taken(&self) -> bool {
        let Some(flow) = &self.flow else {
            return false;
        };
        let bound = shell::keys::ACTIONS.iter().any(|action| {
            flow.bindings()
                .keys_of(action)
                .contains(&crate::bindings::KeyInput::Key(KEY))
        });
        bound || flow.settings_menu().rebinding.is_some()
    }

    fn open_report(&mut self, ctx: &mut Ctx) {
        let reports = self.start.settings_folder.join(FOLDER);
        let reports = std::path::absolute(&reports).unwrap_or(reports);
        let at = shell::replays::Stamp::of_unix(
            shell::replays::unix_now(),
            crate::flow::utc_offset_seconds(),
        );
        let folder = folder_for(&reports, at);
        if let Err(why) = std::fs::create_dir_all(&folder) {
            log::warn!("bug report: {}: {why}", folder.display());
            self.report.told = Some((ctx.time, format!("No bug report: {why}")));
            return;
        }
        use crate::flow::State;
        let pausable = self.flow.as_ref().is_some_and(|flow| match flow.state() {
            State::Playing => true,
            State::Replaying => !flow.replay_paused(),
            _ => false,
        });
        let ticking = self.view.ticking.as_ref();
        let paused_it = pausable && ticking.is_some_and(|t| t.control(Control::Pause(true)));
        let replay = folder.join("match.replay");
        let watched = self.flow.as_ref().and_then(|f| f.watched_file()).cloned();
        if let Some(file) = watched {
            let path = replay;
            self.report.write(move || {
                if let Err(why) = shell::files::write_whole(&path, &file.to_bytes()) {
                    log::warn!("bug report: {}: {why}", path.display());
                }
            });
        } else if let Some(ticking) = ticking {
            ticking.control(Control::Snapshot(replay));
        }
        if let Some(log) = crate::logs::current().map(Path::to_path_buf) {
            let path = folder.join("log.txt");
            self.report.write(move || {
                let kept = std::fs::read_to_string(&log).map(|log| tail(&log, LOG_LINES));
                if let Err(why) = kept.and_then(|kept| std::fs::write(&path, kept)) {
                    log::warn!("bug report: {}: {why}", path.display());
                }
            });
        }
        let grabbed = ctx.input.grabbed;
        if grabbed {
            ctx.grab_cursor(false);
        }
        log::info!("bug report: opened in {}", folder.display());
        self.report.open = Some(Open {
            text: String::new(),
            context: self.report_context(ctx, at),
            folder,
            shot_due: true,
            paused_it,
            grabbed,
        });
    }

    fn report_typed(&mut self, ctx: &mut Ctx, input: &Input) {
        let Some(open) = &mut self.report.open else {
            return;
        };
        let enter = input.pressed(KeyCode::Enter) || input.pressed(KeyCode::NumpadEnter);
        let shift = input.key(KeyCode::ShiftLeft) || input.key(KeyCode::ShiftRight);
        if input.pressed(KeyCode::Escape) {
            self.close_report(ctx, false);
        } else if enter && !shift {
            self.close_report(ctx, true);
        } else {
            edited(&mut open.text, &input.typed, input.backspace, enter);
        }
    }

    fn close_report(&mut self, ctx: &mut Ctx, keep: bool) {
        let Some(open) = self.report.open.take() else {
            return;
        };
        if open.paused_it {
            if let Some(ticking) = &self.view.ticking {
                ticking.control(Control::Pause(false));
            }
        }
        if open.grabbed {
            ctx.grab_cursor(self.grab_asked);
        }
        self.report.join();
        let told = if keep {
            let path = open.folder.join("report.md");
            let report = written(&open.text, &open.context, &open.folder);
            match std::fs::write(&path, report) {
                Ok(()) => {
                    log::info!("bug report: saved {}", path.display());
                    format!("Bug report saved in {}", slashed(&open.folder))
                }
                Err(why) => format!("The bug report could not be saved: {why}"),
            }
        } else {
            let _ = std::fs::remove_dir_all(&open.folder);
            "Bug report dropped".to_string()
        };
        self.report.told = Some((ctx.time, told));
    }

    /// Where the game stood as the report was opened, a line a fact.
    fn report_context(&self, ctx: &Ctx, at: shell::replays::Stamp) -> String {
        let mut lines = vec![
            format!(
                "- when: {:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                at.year, at.month, at.day, at.hour, at.minute, at.second
            ),
            format!("- build: {}", crate::crash::build()),
        ];
        if let Some(flow) = &self.flow {
            lines.push(format!("- screen: {:?}", flow.state()));
            let settings = flow.settings();
            lines.push(format!(
                "- settings: language {}, time of day {:?}, interface {} %",
                settings.language, self.sky.time, settings.interface_size
            ));
        }
        let (w, h) = ctx.renderer.size();
        lines.push(format!(
            "- window: {w} by {h}, {:.0} fps, view {}",
            self.counted.fps,
            ctx.renderer.debug_view.name()
        ));
        let c = &self.camera;
        let f = c.forward();
        lines.push(format!(
            "- eye: at ({:.2}, {:.2}, {:.2}) looking ({:.2}, {:.2}, {:.2}), {:.0}° high, {}",
            c.position.x,
            c.position.y,
            c.position.z,
            f.x,
            f.y,
            f.z,
            c.fov_y.to_degrees(),
            if self.view.free { "free" } else { "a seat's" }
        ));
        let Some(game) = &self.view.game else {
            lines.push(format!(
                "- no match: the menu's ship {}",
                self.config.ship.resource_name
            ));
            return lines.join("\n") + "\n";
        };
        let flow = self.flow.as_ref();
        let kind = if flow.is_some_and(crate::flow::Flow::is_online) {
            "online"
        } else if flow.and_then(|f| f.watched_file()).is_some() {
            "a replay"
        } else if game.local_seat < 0 {
            "watched"
        } else {
            "played"
        };
        let now = &game.now;
        let clock = sim::match_transcript::MatchTranscript::clock(now.tick);
        let config = now.config.as_ref().unwrap_or(&self.config);
        lines.push(format!(
            "- match: {kind}, ship {}, seed {}, {} seats, tick {} ({clock}) of {}",
            config.ship.resource_name, config.match_seed, config.seats, now.tick, now.end_tick
        ));
        lines.push(format!(
            "- seat played {}, eyes on seat {}",
            game.local_seat, now.eyes
        ));
        let seat = usize::try_from(now.eyes)
            .ok()
            .and_then(|eyes| now.seats.get(eyes));
        if let Some(seat) = seat {
            lines.push(format!(
                "- seat {}: piece {}, feet ({:.2}, {:.2}, {:.2}), facing {:.2}, {:?}",
                now.eyes, seat.piece, seat.feet.x, seat.feet.y, seat.feet.z, seat.facing, seat.body
            ));
        }
        if kind != "online" {
            let seat = now.eyes.max(0);
            lines.push(String::new());
            lines.push("Again, on the CPU, then on the GPU at the moment:".into());
            lines.push(String::new());
            lines.push("```sh".into());
            lines.push(format!(
                "cargo run --release -p bots --example replay_check -- \"{{replay}}\" --dump-at {clock} --seat {seat}"
            ));
            lines.push(format!(
                "last_one_dry --replay \"{{replay}}\" --at {clock} --seat {seat}"
            ));
            lines.push("```".into());
        }
        lines.join("\n") + "\n"
    }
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
        crate::hud::draw_photo_line(ui, look, told);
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
