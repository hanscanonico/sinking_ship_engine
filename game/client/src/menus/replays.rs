//! The replays' list, and the plate over the one watched.

use super::parts::{plate, MAIN_H, QUIET_H};
use crate::ui_look::{UiLook, FIELD, FIELD_BORDER, GOLD, LIT, PAPER, SAND};
use shell::replays::{ReplaysChoice, ReplaysMenu};
use shell::{KeyWords, Language, Seats, Words};
use shoal_ui::{Align, Id, Rect, TextStyle, Ui, VAlign, Vec2};
use sim::match_transcript::MatchTranscript;
use sim::replay_file::ReplayFile;

/// By its keys (Space, Escape) or its plate's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayPress {
    /// Toggles.
    Pause,
    /// The next of its paces, then its own again.
    Pace,
    /// The next frame kept as a picture, the plate not in it (ADR 0186).
    Photo,
    Leave,
    /// To `tick` of its match, the eyes kept in `seat` (ADR 0199).
    Seek {
        tick: i32,
        seat: i32,
    },
}

/// Ticks Left and Right step a replay by: ten seconds.
pub const REPLAY_STEP: i32 = 10 * sim::ticks::Ticks::RATE;

const REPLAY_ROW: f32 = 64.0;

pub fn replays_focus(rows: usize) -> Id {
    if rows > 0 {
        Id::new("replays.watch").with(0)
    } else {
        Id::new("replays.back")
    }
}

/// Newest first; `scroll` in logical pixels, kept by the caller, follows the focus.
pub fn draw_replays(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    menu: &ReplaysMenu,
    scroll: &mut f32,
    wheel: f32,
) -> Option<ReplaysChoice> {
    let screen = ui.screen();
    let size = Vec2::new(820.0, 560.0);
    let outer = Rect::new(64.0, screen.h - 48.0 - size.y, size.x, size.y);
    let inner = plate(ui, look, outer);
    let title_h = 30.0 * 1.4;
    ui.text(
        Vec2::new(inner.x, inner.y),
        &lang.t("Replays"),
        &look.plate_title(),
    );
    let list = Rect::new(
        inner.x,
        inner.y + title_h + 12.0,
        inner.w,
        inner.h - title_h - 12.0 - 16.0 - MAIN_H,
    );
    let head = TextStyle::new(look.serif, 17.0, PAPER);
    let sub = TextStyle::new(look.serif, 14.0, PAPER.fade(0.65));
    let mut chosen = None;
    if menu.rows.is_empty() {
        ui.text_in(list, &menu.empty, &sub.size(16.0), VAlign::Top);
    }

    let total = REPLAY_ROW * menu.rows.len() as f32;
    let max_scroll = (total - list.h).max(0.0);
    *scroll = (*scroll - wheel * REPLAY_ROW).clamp(0.0, max_scroll);
    let mut focused = None;
    let (watch_w, delete_w, button_h) = (120.0, 110.0, QUIET_H);
    ui.clip(list, |ui| {
        for (at, row) in menu.rows.iter().enumerate() {
            let y = list.y + at as f32 * REPLAY_ROW - *scroll;
            let r = Rect::new(list.x, y, list.w - 10.0, REPLAY_ROW);
            if at % 2 == 1 {
                ui.rect(r, FIELD.fade(0.35), 2.0);
            }
            let words_w = r.w - watch_w - delete_w - 3.0 * 8.0;
            let head_h = ui.measure("Ag", &head, None).y;
            ui.text_in(
                Rect::new(r.x + 8.0, y + 8.0, words_w, head_h),
                &row.head,
                &head,
                VAlign::Top,
            );
            ui.text_in(
                Rect::new(
                    r.x + 8.0,
                    y + 10.0 + head_h,
                    words_w,
                    REPLAY_ROW - head_h - 12.0,
                ),
                &row.sub,
                &sub,
                VAlign::Top,
            );
            let button_y = y + (REPLAY_ROW - button_h) * 0.5;
            let watch = Rect::new(
                r.right() - delete_w - 8.0 - watch_w,
                button_y,
                watch_w,
                button_h,
            );
            let style = if row.watchable {
                look.button(18.0)
            } else {
                look.button_off(18.0)
            };
            let pressed = ui.button(
                Id::new("replays.watch").with(at as u64),
                watch,
                &lang.t("Watch"),
                &style,
            );
            if pressed.clicked && row.watchable {
                chosen = Some(ReplaysChoice::Watch(at));
            }
            let delete = Rect::new(r.right() - delete_w, button_y, delete_w, button_h);
            let gone = ui.button(
                Id::new("replays.delete").with(at as u64),
                delete,
                &lang.t("Delete"),
                &look.button_quiet(),
            );
            if gone.clicked {
                chosen = Some(ReplaysChoice::Delete(at));
            }
            if pressed.focused || gone.focused {
                focused = Some(at);
            }
        }
    });
    // Scrolled into view from the next frame.
    if let Some(at) = focused {
        let top = at as f32 * REPLAY_ROW;
        if top < *scroll {
            *scroll = top;
        } else if top + REPLAY_ROW > *scroll + list.h {
            *scroll = top + REPLAY_ROW - list.h;
        }
    }
    if max_scroll > 0.0 {
        let track = Rect::new(list.right() - 4.0, list.y, 4.0, list.h);
        ui.rect(track, FIELD, 2.0);
        let thumb_h = (track.h * list.h / total).max(24.0);
        let ty = track.y + (track.h - thumb_h) * (*scroll / max_scroll);
        ui.rect(Rect::new(track.x, ty, track.w, thumb_h), GOLD, 2.0);
    }

    let back = Rect::new(inner.x, inner.bottom() - MAIN_H, inner.w, MAIN_H);
    if ui
        .button("replays.back", back, &lang.t("Back"), &look.button_main())
        .clicked
        || ui.input().nav.back
    {
        chosen = Some(ReplaysChoice::Back);
    }
    chosen
}

/// The Unity game's ReplayPlate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayPlate {
    /// "01:02.3 / 03:10.0".
    pub clock: String,
    pub seat: String,
    /// "" until the end of a match that ended.
    pub result: String,
    pub hints: String,
    pub play: String,
    /// "1×", "2×", "4×".
    pub pace: String,
    /// Shown, and its match's last.
    pub ticks: (i32, i32),
    /// The seat whose eyes it is in, or was before the eye flew free.
    pub eyes: i32,
    /// Left and Right step it: not while they fly a free eye.
    pub stepped: bool,
}

impl ReplayPlate {
    /// `to_list`: Escape goes back to the replays' list, not the menu.
    pub fn of(
        lang: &Language,
        keys: &KeyWords,
        replay: &ReplayFile,
        tick: i32,
        (eyes, free): (i32, bool),
        (paused, pace): (bool, f64),
        to_list: bool,
    ) -> ReplayPlate {
        let last = replay.log.as_ref().map_or(0, |log| log.last_tick() + 1);
        let at_end = tick >= last;
        let watched = replay.choices.as_ref().is_some_and(|c| c.watch);
        let seats = if watched {
            Seats::watching()
        } else {
            Seats::offline()
        };
        let words = Words::new(lang, keys, &seats);
        let seat = if eyes < 0 {
            String::new()
        } else if watched {
            shell::language::capital(&lang.f(
                "through %s's eyes",
                &[words.results_name(eyes, true).into()],
            ))
        } else {
            shell::language::capital(&words.whose_view(eyes))
        };
        let result = if at_end && replay.ended {
            shell::replays::winner(lang, replay.winner, replay.ended, watched)
        } else {
            String::new()
        };
        let hint = |keys: &str, action: &str| format!("{keys} {}", lang.t(action));
        let (pause, leave) = if keys.pad {
            let word = |action| keys.word(action).to_string();
            (word("replay_pause"), word("back"))
        } else {
            (lang.key("Space"), lang.key("Esc"))
        };
        let mut hints = vec![
            hint(&pause, "pause"),
            hint(
                &format!(
                    "{} {}",
                    keys.word("spectate_previous"),
                    keys.word("spectate_next")
                ),
                "seat",
            ),
        ];
        let stepped = eyes >= 0 && !free;
        if stepped {
            hints.push("← → 10 s".to_string());
        }
        hints.push(hint(&leave, if to_list { "back" } else { "menu" }));
        let hints = hints.join(crate::ui_look::SEPARATOR);
        ReplayPlate {
            clock: format!(
                "{} / {}",
                MatchTranscript::clock(tick.min(last)),
                MatchTranscript::clock(last)
            ),
            seat,
            result,
            hints,
            play: if paused || at_end {
                lang.t_in("Play", "replay")
            } else {
                lang.t("Pause")
            },
            pace: format!("{pace}×"),
            ticks: (tick.min(last), last),
            eyes,
            stepped,
        }
    }
}

/// The replay's plate, its timeline's row included.
pub const REPLAY_PLATE_H: f32 = 130.0 + REPLAY_LINE_H;
const REPLAY_LINE_H: f32 = 16.0;

/// The timeline: its match from the left edge to the right, a click anywhere on it a moment.
pub(super) fn replay_timeline(inner: Rect) -> Rect {
    Rect::new(inner.x, inner.y + QUIET_H + 10.0, inner.w, 4.0)
}

pub fn draw_replay_plate(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    plate: &ReplayPlate,
) -> Option<ReplayPress> {
    let screen = ui.screen();
    let size = Vec2::new(660.0, REPLAY_PLATE_H);
    let outer = Rect::new(
        (screen.w - size.x) * 0.5,
        screen.h - 20.0 - size.y,
        size.x,
        size.y,
    );
    look.plaque(ui, outer);
    let inner = outer.inset_xy(28.0, 16.0);
    let mut pressed = None;
    let (tick, last) = plate.ticks;
    let line = replay_timeline(inner);
    // Wider than it is drawn: a click just past an end is that end.
    let over = ui.interact(Id::new("replay.timeline"), line.inset_xy(-6.0, -6.0), false);
    let share = if last > 0 {
        (tick as f32 / last as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ui.rect(line, FIELD_BORDER, 2.0);
    ui.rect(Rect::new(line.x, line.y, line.w * share, line.h), GOLD, 2.0);
    let knob = Rect::new(line.x + line.w * share - 5.0, line.y - 3.0, 10.0, 10.0);
    ui.rect(knob, if over.hovered { LIT } else { GOLD }, 5.0);
    if let (true, Some(mouse)) = (over.clicked && last > 0, ui.input().mouse) {
        let share = ((mouse.x - line.x) / line.w).clamp(0.0, 1.0);
        pressed = Some(ReplayPress::Seek {
            tick: (share * last as f32).round() as i32,
            seat: plate.eyes,
        });
    }
    let button_w = 110.0;
    let play = Rect::new(inner.x, inner.y, button_w, QUIET_H);
    if ui
        .button("replay.play", play, &plate.play, &look.button(18.0))
        .clicked
    {
        pressed = Some(ReplayPress::Pause);
    }
    let pace = Rect::new(play.right() + 8.0, inner.y, 56.0, QUIET_H);
    if ui
        .button("replay.pace", pace, &plate.pace, &look.button_quiet())
        .clicked
    {
        pressed = Some(ReplayPress::Pace);
    }
    let back = Rect::new(inner.right() - button_w, inner.y, button_w, QUIET_H);
    if ui
        .button("replay.back", back, &lang.t("Back"), &look.button_quiet())
        .clicked
    {
        pressed = Some(ReplayPress::Leave);
    }
    let photo = Rect::new(back.x - 8.0 - 90.0, inner.y, 90.0, QUIET_H);
    if ui
        .button(
            "replay.photo",
            photo,
            &lang.t("Photo"),
            &look.button_quiet(),
        )
        .clicked
    {
        pressed = Some(ReplayPress::Photo);
    }
    let middle = Rect::new(inner.x, inner.y, inner.w, QUIET_H);
    let clock = TextStyle::new(look.serif_bold, 20.0, PAPER).align(Align::Center);
    ui.text_in(middle, &plate.clock, &clock, VAlign::Middle);
    let line = TextStyle::new(look.serif, 16.0, SAND).align(Align::Center);
    let mut y = inner.y + QUIET_H + 6.0 + REPLAY_LINE_H;
    let said = if plate.result.is_empty() {
        plate.seat.clone()
    } else {
        format!(
            "{}{}{}",
            plate.result,
            crate::ui_look::SEPARATOR,
            plate.seat
        )
    };
    ui.text_in(
        Rect::new(inner.x, y, inner.w, 22.0),
        &said,
        &line,
        VAlign::Top,
    );
    y += 26.0;
    let hints = TextStyle::new(look.serif, 14.0, PAPER.fade(0.65)).align(Align::Center);
    ui.text_in(
        Rect::new(inner.x, y, inner.w, 20.0),
        &plate.hints,
        &hints,
        VAlign::Top,
    );
    pressed
}
