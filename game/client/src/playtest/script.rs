//! A script's commands, read from its words.

use super::places::Place;
use shoal_app::{KeyCode, PadButton};
use sim::input_frame::InputFrame;
use std::fmt::Write as _;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Command {
    Move(f64, f64),
    Look(f64, Option<f64>),
    Turn(f64),
    Spin(f64),
    Pitch(f64),
    Hold(i32),
    Release(i32),
    Shot(String),
    Log,
    Every(f64),
    Free(bool),
    Cycle(i32),
    Key(KeyCode),
    Type(String),
    HoldKey(KeyCode, bool),
    Pad(PadButton),
    Unplug,
    HoldPad(PadButton, bool),
    /// Whether the right one, and where.
    Stick(bool, (f32, f32)),
    /// Fractions of the window across and down.
    Click(f64, f64),
    Point(f64, f64),
    Place(Place),
    Press(String),
    Labels,
    /// `quick`, `create` or `join CODE`.
    Online(String),
    Until(String, f64),
    Chaos(Option<u64>),
    Monkey(Option<u64>),
    Fight(bool),
    Give(String, i32, Option<i32>),
    Put(i32, [f64; 3]),
    Near(i32, f64),
    Face(Option<i32>),
    Quit,
    /// A folder's name under `--record`'s (`""` itself), or no longer (`None`).
    Rec(Option<String>),
    Glide(f64, [f32; 3], [f32; 3]),
    Track(Option<(i32, f64, f64)>),
    Pace(f64),
    Hud(bool),
    Fov(f64),
    View(shoal_render::DebugView),
}

/// Its number, or its title any case with `_` for its spaces (`heavy_hands`, `Finder`).
pub(super) fn kind_named(
    kinds: &[std::sync::Arc<sim::bonus_kind::BonusKind>],
    name: &str,
) -> Option<i32> {
    if let Ok(at) = name.parse::<usize>() {
        return (at < kinds.len()).then_some(at as i32);
    }
    let plain = |words: &str| words.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    let wanted = plain(name);
    kinds
        .iter()
        .position(|kind| plain(&kind.title) == wanted)
        .map(|at| at as i32)
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Step {
    /// Seconds of match.
    at: f64,
    command: Command,
}

pub(super) fn button(name: &str) -> Option<i32> {
    Some(match name {
        "shove" => InputFrame::SHOVE,
        "brace" => InputFrame::BRACE,
        "jump" => InputFrame::JUMP,
        "grab" => InputFrame::GRAB,
        _ => return None,
    })
}

fn key_code(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    let name = name.to_ascii_lowercase();
    Some(match name.as_str() {
        "enter" | "return" => Enter,
        "escape" | "esc" => Escape,
        "space" => Space,
        "tab" => Tab,
        "backspace" => Backspace,
        "up" => ArrowUp,
        "down" => ArrowDown,
        "left" => ArrowLeft,
        "right" => ArrowRight,
        "shift" => ShiftLeft,
        _ => {
            let letters = [
                KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN,
                KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
            ];
            let digits = [
                Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
            ];
            let fs = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
            let mut chars = name.chars();
            match (chars.next(), chars.as_str()) {
                (Some(c @ 'a'..='z'), "") => letters[(c as u8 - b'a') as usize],
                (Some(c @ '0'..='9'), "") => digits[(c as u8 - b'0') as usize],
                (Some('f'), n) => *fs.get(n.parse::<usize>().ok()?.checked_sub(1)?)?,
                _ => return None,
            }
        }
    })
}

fn pad_button(name: &str) -> Option<PadButton> {
    Some(match name.to_ascii_lowercase().as_str() {
        "a" => PadButton::South,
        "b" => PadButton::East,
        "x" => PadButton::West,
        "y" => PadButton::North,
        "lb" => PadButton::LeftShoulder,
        "rb" => PadButton::RightShoulder,
        "lt" => PadButton::LeftTrigger,
        "rt" => PadButton::RightTrigger,
        "back" => PadButton::Select,
        "start" => PadButton::Start,
        "l3" => PadButton::LeftStick,
        "r3" => PadButton::RightStick,
        "up" => PadButton::DpadUp,
        "down" => PadButton::DpadDown,
        "left" => PadButton::DpadLeft,
        "right" => PadButton::DpadRight,
        _ => return None,
    })
}

pub(super) fn parse(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    let mut at = 0.0f64;
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("");
        for part in line.split(';') {
            let words: Vec<&str> = part.split_whitespace().collect();
            let Some((&verb, rest)) = words.split_first() else {
                continue;
            };
            let bad = |why: &str| format!("line {}: `{}`: {why}", n + 1, part.trim());
            let num = |i: usize| -> Result<f64, String> {
                rest.get(i)
                    .ok_or_else(|| bad("a number is missing"))?
                    .parse::<f64>()
                    .map_err(|_| bad("not a number"))
            };
            let buttons = || -> Result<i32, String> {
                if rest.is_empty() {
                    return Err(bad("which button?"));
                }
                rest.iter().try_fold(0, |bits, name| {
                    button(name)
                        .map(|b| bits | b)
                        .ok_or_else(|| bad("buttons are shove, brace, jump, grab"))
                })
            };
            let mut push = |command| steps.push(Step { at, command });
            match verb {
                "wait" => at += num(0)?.max(0.0),
                "at" => at = num(0)?.max(0.0),
                "move" => push(Command::Move(num(0)?, num(1)?)),
                "stop" => push(Command::Move(0.0, 0.0)),
                "look" => push(Command::Look(num(0)?, num(1).ok())),
                "turn" => push(Command::Turn(num(0)?)),
                "spin" => push(Command::Spin(num(0)?)),
                "pitch" => push(Command::Pitch(num(0)?)),
                "hold" => push(Command::Hold(buttons()?)),
                "release" => push(Command::Release(buttons()?)),
                "tap" => {
                    let bit = button(rest.first().copied().unwrap_or(""))
                        .ok_or_else(|| bad("buttons are shove, brace, jump, grab"))?;
                    let long = num(1).unwrap_or(0.1).max(1.0 / 30.0);
                    push(Command::Hold(bit));
                    steps.push(Step {
                        at: at + long,
                        command: Command::Release(bit),
                    });
                }
                "shot" => push(Command::Shot(
                    rest.first().ok_or_else(|| bad("where to?"))?.to_string(),
                )),
                "log" => push(Command::Log),
                "press" if !rest.is_empty() => push(Command::Press(rest.join(" "))),
                "labels" => push(Command::Labels),
                "outside" => push(Command::Place(Place::Outside)),
                "camera" => push(Command::Place(Place::At(
                    [num(0)? as f32, num(1)? as f32, num(2)? as f32],
                    [num(3)? as f32, num(4)? as f32, num(5)? as f32],
                ))),
                "until" if !rest.is_empty() => {
                    // A last word that is a number is the most it waits (else 600 s).
                    let (words, most) = match rest.last().and_then(|w| w.parse::<f64>().ok()) {
                        Some(most) if rest.len() > 1 => (&rest[..rest.len() - 1], most),
                        _ => (rest, 600.0),
                    };
                    push(Command::Until(words.join(" "), most));
                }
                "every" => push(Command::Every(num(0)?.max(0.0))),
                "free" => push(Command::Free(true)),
                "follow" => push(Command::Free(false)),
                "next" => push(Command::Cycle(1)),
                "type" => push(Command::Type(rest.join(" "))),
                "key" | "hold_key" | "release_key" => {
                    let name = rest.first().copied().unwrap_or("");
                    let key = key_code(name).ok_or_else(|| bad("no such key"))?;
                    push(match verb {
                        "key" => Command::Key(key),
                        "hold_key" => Command::HoldKey(key, true),
                        _ => Command::HoldKey(key, false),
                    });
                }
                "unplug" => push(Command::Unplug),
                "pad" | "hold_pad" | "release_pad" => {
                    let name = rest.first().copied().unwrap_or("");
                    let button = pad_button(name).ok_or_else(|| bad("no such button"))?;
                    push(match verb {
                        "pad" => Command::Pad(button),
                        "hold_pad" => Command::HoldPad(button, true),
                        _ => Command::HoldPad(button, false),
                    });
                }
                "stick" => {
                    let right = match rest.first().copied() {
                        Some("left") => false,
                        Some("right") => true,
                        _ => return Err(bad("which stick: left or right?")),
                    };
                    push(Command::Stick(right, (num(1)? as f32, num(2)? as f32)));
                }
                "click" => push(Command::Click(num(0)?, num(1)?)),
                "point" => push(Command::Point(num(0)?, num(1)?)),
                "fight" => push(Command::Fight(rest.first().copied() != Some("off"))),
                "monkey" => push(match rest.first().copied() {
                    Some("off") => Command::Monkey(None),
                    _ => Command::Monkey(Some(num(0).map_or(1, |n| n as u64))),
                }),
                "chaos" => push(match rest.first().copied() {
                    Some("off") => Command::Chaos(None),
                    _ => Command::Chaos(Some(num(0).map_or(1, |n| n as u64))),
                }),
                "previous" => push(Command::Cycle(-1)),
                "give" => push(Command::Give(
                    rest.first().ok_or_else(|| bad("which kind?"))?.to_string(),
                    num(1).map_or(1, |n| n.max(1.0) as i32),
                    num(2).ok().map(|seat| seat as i32),
                )),
                "put" => push(Command::Put(num(0)? as i32, [num(1)?, num(2)?, num(3)?])),
                "near" => push(Command::Near(
                    num(0)? as i32,
                    num(1).unwrap_or(2.0).max(0.3),
                )),
                "face" => push(Command::Face(num(0).ok().map(|seat| seat as i32))),
                "online" if !rest.is_empty() => push(Command::Online(rest.join(" "))),
                "quit" => push(Command::Quit),
                "rec" => push(Command::Rec(match rest.first().copied() {
                    Some("off") => None,
                    name => Some(name.unwrap_or("").to_string()),
                })),
                "glide" => push(Command::Glide(
                    num(0)?.max(0.0),
                    [num(1)? as f32, num(2)? as f32, num(3)? as f32],
                    [num(4)? as f32, num(5)? as f32, num(6)? as f32],
                )),
                "track" => push(match rest.first().copied() {
                    Some("off") => Command::Track(None),
                    _ => Command::Track(Some((
                        num(0)? as i32,
                        num(1).unwrap_or(4.0),
                        num(2).unwrap_or(2.0),
                    ))),
                }),
                "pace" => push(Command::Pace(num(0)?.clamp(0.05, 50.0))),
                "hud" => push(Command::Hud(rest.first().copied() != Some("off"))),
                "fov" => push(Command::Fov(num(0)?.clamp(10.0, 120.0))),
                "view" => push(Command::View(
                    rest.first()
                        .and_then(|name| shoal_render::DebugView::parse(name))
                        .ok_or_else(|| {
                            bad(&format!("one of {}", shoal_render::DebugView::names()))
                        })?,
                )),
                _ => return Err(bad("no such command")),
            }
        }
    }
    // A tap's release goes in among the steps after it: by time, the script's order kept.
    steps.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(steps)
}
