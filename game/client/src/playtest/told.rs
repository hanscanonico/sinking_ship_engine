//! The run's log: its events, the state's line, and what the match told since the last frame.

use super::FrameNote;
use crate::match_loop::Shown;
use sim::player_state::PlayerBody;
use std::fmt::Write as _;
use std::io::Write;

pub(super) struct Log(Box<dyn Write + Send>);

impl Log {
    /// `-` is the standard output.
    pub fn open(path: &str) -> Result<Log, String> {
        if path == "-" {
            return Ok(Log(Box::new(std::io::stdout())));
        }
        if let Some(dir) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let file = std::fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
        Ok(Log(Box::new(std::io::BufWriter::new(file))))
    }

    pub fn write(&mut self, line: &str) {
        let _ = writeln!(self.0, "{line}");
        let _ = self.0.flush();
    }

    pub fn event(&mut self, seconds: f64, kind: &str, what: &str) {
        println!("playtest {seconds:7.2}s {kind}: {what}");
        let (kind, what) = (json(kind), json(what));
        self.write(&format!(
            "{{\"t\":{seconds:.2},\"event\":{kind},\"what\":{what}}}"
        ));
    }
}

/// What the match last told: only what is new is an event.
#[derive(Default)]
pub(super) struct Told {
    body: Option<PlayerBody>,
    eyes: Option<i32>,
    feed: Vec<String>,
    banner: String,
    chips: Vec<String>,
    left: String,
    /// The match plays on after the win is told (ADR 0107).
    won: bool,
    over: bool,
    results: bool,
}

impl Told {
    pub fn watch(&mut self, game: &Shown, seconds: f64, log: &mut Log) {
        let now = &game.now;
        if let Some(me) = now.seats.get(game.local_seat.max(0) as usize) {
            let was = self.body.replace(me.body);
            if let Some(was) = was.filter(|was| *was != me.body) {
                let (piece, at) = (me.piece, me.feet);
                let what = format!(
                    "{was:?} -> {:?} at piece {piece} feet ({:.1}, {:.1}, {:.1})",
                    me.body, at.x, at.y, at.z
                );
                log.event(seconds, "body", &what);
            }
        }
        let was = self.eyes.replace(now.eyes);
        if let Some(was) = was.filter(|was| *was != now.eyes) {
            let what = format!("seat {was} -> seat {}", now.eyes);
            log.event(seconds, "eyes", &what);
        }
        let feed: Vec<String> = now.feed.iter().map(|l| l.text.clone()).collect();
        for line in feed.iter().filter(|line| !self.feed.contains(line)) {
            log.event(seconds, "feed", line);
        }
        self.feed = feed;
        if let Some(hud) = now.hud.as_deref() {
            if !hud.banner.is_empty() && hud.banner != self.banner {
                log.event(seconds, "banner", &hud.banner);
            }
            self.banner.clone_from(&hud.banner);
            for chip in hud.chips.iter().filter(|chip| !self.chips.contains(chip)) {
                log.event(seconds, "chip", chip);
            }
            self.chips.clone_from(&hud.chips);
            if hud.seats_left != self.left {
                self.left.clone_from(&hud.seats_left);
                log.event(seconds, "seats", &self.left);
            }
        }
        let ending = &now.ending;
        if ending.won && !std::mem::replace(&mut self.won, true) {
            log.event(seconds, "won", "the seat played won; the match plays on");
        }
        if ending.over && !std::mem::replace(&mut self.over, true) {
            log.event(seconds, "over", "the match is over");
        }
        if let (Some(results), false) = (&ending.results, self.results) {
            self.results = true;
            let mut what = format!("{} | {}", results.title, results.fate);
            for row in results.rows.iter().take(4) {
                let _ = write!(what, " | {row:?}");
            }
            log.event(seconds, "results", &what);
        }
    }
}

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
