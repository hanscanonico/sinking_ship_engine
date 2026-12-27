//! The state's line in the log.

use super::FrameNote;
use crate::match_loop::Shown;
use sim::player_state::PlayerBody;
use std::fmt::Write as _;

pub(super) fn state_line(game: &Shown, seconds: f64, note: &FrameNote<'_>) -> String {
    // A replay or a watched match has no seat of its own: the one whose eyes are shown.
    let seat = if game.local_seat >= 0 {
        game.local_seat
    } else {
        game.now.eyes.max(0)
    } as usize;
    let mut line = format!(
        "{{\"t\":{seconds:.2},\"tick\":{},\"fps\":{:.0},\"frame_ms\":{:.2},\"ev\":{:.2},\"camera\":[{:.3},{:.3},{:.3}]",
        game.now.tick,
        note.fps,
        note.frame_ms,
        (note.exposure)(),
        note.eye[0],
        note.eye[1],
        note.eye[2]
    );
    if let Some(me) = game.now.seats.get(seat) {
        let wish = *game.wish();
        let _ = write!(
            line,
            ",\"seat\":{seat},\"body\":\"{:?}\",\"piece\":{},\"feet\":[{:.2},{:.2},{:.2}],\"facing\":{:.1},\"look\":{:.1},\"pitch\":{:.1},\"buttons\":{}",
            me.body,
            me.piece,
            me.feet.x,
            me.feet.y,
            me.feet.z,
            me.facing.to_degrees(),
            wish.yaw.to_degrees(),
            wish.pitch.to_degrees(),
            wish.buttons
        );
        // Bonuses held, by kind: when its bands are on its chest.
        let entries = sim::snapshot_field::field(&game.now.snapshot, "seats").as_records();
        if let Some(entry) = sim::match_state::MatchState::entry_of(entries, seat as i32) {
            let held = sim::snapshot_field::field(&entry, "bonuses").as_ints();
            let _ = write!(line, ",\"bonuses\":{held:?}");
            // Its hands on a steep face (ADR 0106).
            let hang = sim::snapshot_field::field(&entry, "hang").as_i32();
            let scrambling = sim::snapshot_field::field(&entry, "scrambling").as_bool();
            let _ = write!(line, ",\"hang\":{hang},\"scrambling\":{scrambling}");
        }
    }
    let out = game
        .now
        .seats
        .iter()
        .filter(|s| s.body == PlayerBody::Out)
        .count();
    let swimming = game
        .now
        .seats
        .iter()
        .filter(|s| s.body == PlayerBody::Swimming)
        .count();
    // `eye`: how high over its feet the eye looked through may stand, and wants to (ADR 0079).
    let _ = write!(
        line,
        ",\"seats\":{},\"out\":{out},\"swimming\":{swimming},\"eyes\":{},\"eye\":[{:.2},{:.2}]",
        game.now.seats.len(),
        game.now.eyes,
        game.now.eye_room,
        game.now.eye_wanted
    );
    if let Some(hud) = game.now.hud.as_deref() {
        let _ = write!(
            line,
            ",\"clock\":{},\"left\":{},\"heel\":{:.1},\"trim\":{:.1}",
            json(&hud.clock),
            json(&hud.seats_left),
            hud.dials.heel_deg,
            hud.dials.trim_deg
        );
    }
    line.push('}');
    line
}

pub(super) fn json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
