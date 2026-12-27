//! F8: a report opened, typed and kept beside the running game.

use super::Play;
use crate::bug_report::*;
use crate::match_order::Control;
use shoal_app::{Ctx, Input, KeyCode};
use std::path::Path;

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
        let at = crate::local_time::stamp_now();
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
        let watched = self.flow.as_ref().and_then(|f| f.watching()).cloned();
        if let Some(file) = watched {
            let path = replay;
            self.report.writing.start(move || {
                if let Err(why) = shell::files::write_whole(&path, &file.to_bytes()) {
                    log::warn!("bug report: {}: {why}", path.display());
                }
            });
        } else if let Some(ticking) = ticking {
            ticking.control(Control::Snapshot(replay));
        }
        if let Some(log) = crate::logs::current().map(Path::to_path_buf) {
            let path = folder.join("log.txt");
            self.report.writing.start(move || {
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
        self.report.writing.join();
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
        } else if flow.and_then(|f| f.watching()).is_some() {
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
