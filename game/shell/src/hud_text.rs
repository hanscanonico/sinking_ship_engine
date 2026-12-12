//! What the HUD says, from the snapshot and nothing else: seats left, the clock, the countdown,
//! the goal, the keys while play begins and the line once the local seat is out.

use std::sync::Arc;

use sim::bonus_kind::BonusKind;
use sim::bonus_rules::BonusRules;
use sim::faces::Up;
use sim::grab_reach::Pressed;
use sim::match_state::MatchState;
use sim::player_state::Cause;
use sim::room_index::RoomIndex;
use sim::ship_layout::ShipLayout;
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;

use crate::f;
use crate::keys::KeyWords;
use crate::language::Language;

/// How long "Go!" stays up once the countdown is over, in seconds.
pub const GO_SECONDS: f64 = 0.8;

/// How long the keys' hints stay up once the countdown is over, in seconds.
pub const HINT_SECONDS: f64 = 6.0;

/// Who the seats are: the seat played here, and every seat's name where a match names them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seats {
    /// The seat the local player plays (MatchLoop.LocalSeat): 0 offline; -1 for a watcher.
    pub local: i32,
    /// Every seat's name where a match names them; `None` for You and the bots.
    pub names: Option<Vec<String>>,
    /// A server's match (ADR 0120): nothing pauses, so the pause key is said as the menu's.
    pub online: bool,
}

impl Seats {
    /// Seat 0 played here, the rest bots.
    pub fn offline() -> Seats {
        Seats {
            local: 0,
            names: None,
            online: false,
        }
    }

    /// Nobody played here: every seat a bot.
    pub fn watching() -> Seats {
        Seats {
            local: -1,
            names: None,
            online: false,
        }
    }
}

/// Everything the HUD's words need: the language, the keys as bound, and who the seats are.
#[derive(Clone, Copy, Debug)]
pub struct Words<'a> {
    /// The language in use.
    pub lang: &'a Language,
    /// The keys, as bound on the device last used.
    pub keys: &'a KeyWords,
    /// Who the seats are.
    pub seats: &'a Seats,
}

impl<'a> Words<'a> {
    /// The words of a language, keys and seats.
    pub fn new(lang: &'a Language, keys: &'a KeyWords, seats: &'a Seats) -> Words<'a> {
        Words { lang, keys, seats }
    }

    /// The keys for play, as the game reads them: "WASD move  ·  Space jump  ·  F / left
    /// click shove  ·  Shift / right click brace  ·  G grab  ·  Esc pause" ("Esc menu" online,
    /// where nothing pauses); on a pad "Left stick move  ·  …" as its words have it.
    pub fn controls(&self) -> String {
        let lang = self.lang;
        let hint = |keys: &str, action: &str| format!("{keys} {}", lang.t(action));
        let ways: Vec<&str> = ["move_up", "move_left", "move_down", "move_right"]
            .iter()
            .map(|action| self.keys.word(action))
            .collect();
        let letters = ways.iter().all(|way| way.chars().count() == 1);
        let moving = if self.keys.pad {
            ways[0].to_string()
        } else {
            ways.join(if letters { "" } else { " " })
        };
        [
            hint(&moving, "move"),
            hint(self.keys.word("jump"), "jump"),
            hint(self.keys.both("shove"), "shove"),
            hint(self.keys.both("brace"), "brace"),
            hint(self.keys.word("grab"), "grab"),
            hint(
                self.keys.word("pause"),
                if self.seats.online { "menu" } else { "pause" },
            ),
        ]
        .join("  ·  ")
    }

    fn before_key(&self) -> &str {
        self.keys.word("spectate_previous")
    }

    fn after_key(&self) -> &str {
        self.keys.word("spectate_next")
    }

    /// What moves the view to another seat's eyes once out, said ahead, as the pause lists it: "Q / E to switch once you are out".
    pub fn switch_once_out(&self) -> String {
        f!(
            self.lang,
            "%s / %s to switch once you are out",
            self.before_key(),
            self.after_key()
        )
    }

    /// The seats still in, of how many: "Seats left 2 / 3".
    pub fn seats_left(&self, seats: &[Arc<Snapshot>]) -> String {
        let left = seats
            .iter()
            .filter(|seat| !field(seat, "out").as_bool())
            .count();
        f!(self.lang, "Seats left %d / %d", left, seats.len())
    }

    /// The countdown at a tick of a match counted down over so many ticks: whole seconds left, then "Go!" for a moment, else nothing.
    pub fn countdown(&self, tick: i32, countdown: i32) -> String {
        let left = countdown - tick;
        if left > 0 {
            return (Ticks::to_seconds(left).ceil() as i32).to_string();
        }
        if countdown > 0 && -left < Ticks::from_seconds(GO_SECONDS) {
            return self.lang.t("Go!");
        }
        String::new()
    }

    /// What a seat plays for — asked of the player, or, not playing, told a watcher.
    pub fn goal(&self, playing: bool) -> String {
        self.lang.t(if playing {
            "Stay aboard as long as she floats."
        } else {
            "They stay aboard as long as she floats."
        })
    }

    /// How a seat out of the match went: sunk inside her as she went, drowned with its head
    /// under, frozen where the cold put it out aboard, else overboard.
    pub fn out_word(&self, cause: Cause, aboard: bool) -> String {
        self.lang.t(match cause {
            Cause::WithHer => "Sunk",
            Cause::Drowned => "Drowned",
            _ if aboard => "Frozen",
            _ => "Overboard",
        })
    }

    /// A place as the language writes it: in English 1st, 2nd, 3rd, 4th, 11th.
    pub fn ordinal(&self, place: i32) -> String {
        self.lang.ordinal(place)
    }

    /// A seat's name: its own where the match names them, else You on the local seat and Bot N, by seat, for the rest.
    pub fn seat_name(&self, seat: i32) -> String {
        if let Some(names) = &self.seats.names {
            if seat >= 0 && (seat as usize) < names.len() {
                return names[seat as usize].clone();
            }
        }
        if seat == self.seats.local {
            self.lang.t("You")
        } else {
            f!(self.lang, "Bot %d", seat)
        }
    }

    /// A seat's name as the results say it: with no local seat (watched), Bot 1 on from the first (the Unity game's ResultsText.SeatName).
    pub fn results_name(&self, seat: i32, watched: bool) -> String {
        if watched && self.seats.names.is_none() {
            f!(self.lang, "Bot %d", seat + 1)
        } else {
            self.seat_name(seat)
        }
    }

    /// Whose view it is: the local seat's own, or another's eyes.
    pub fn whose_view(&self, seat: i32) -> String {
        if seat == self.seats.local {
            self.lang.t("through your own eyes")
        } else {
            f!(self.lang, "through %s's eyes", self.seat_name(seat))
        }
    }

    /// The line along the bottom while the local seat is out and the match goes on: how it
    /// went, its place of so many seats, and whose eyes the view is in; under it what moves
    /// to another's.
    pub fn spectating(&self, cause: Cause, place: i32, seats: usize, eyes: i32) -> String {
        f!(
            self.lang,
            "%s — %s of %d   ·   %s\n%s / %s to switch",
            self.out_word(cause, false),
            self.ordinal(place),
            seats,
            self.whose_view(eyes),
            self.before_key(),
            self.after_key()
        )
    }

    /// Whose view it names from the free camera: nobody's.
    pub fn free_view(&self) -> String {
        self.lang.t("free camera")
    }

    /// Whose view it is from the observer camera: watching the local seat, or another.
    pub fn observing(&self, seat: i32) -> String {
        if seat == self.seats.local {
            self.lang.t("watching you")
        } else {
            f!(self.lang, "watching %s", self.seat_name(seat))
        }
    }

    /// What the follow key does from the free camera.
    pub fn follow(&self, following: bool) -> String {
        format!(
            "{} {}",
            self.keys.word("spectate_follow"),
            self.lang.t(if following { "let go" } else { "follow" })
        )
    }

    /// Whose view it names from the ghost: nobody's.
    pub fn ghost_view(&self) -> String {
        self.lang.t("ghost")
    }

    /// What the ghost's key does: into the ghost, or back to the eyes.
    pub fn ghost(&self, ghost: bool) -> String {
        format!(
            "{} {}",
            self.keys.word("spectate_ghost"),
            self.lang.t(if ghost { "eyes" } else { "ghost" })
        )
    }

    /// The spectating line with the detached views (the Godot game's spectating_text).
    pub fn spectating_from(&self, out: &OutLine, view: &ViewLine) -> String {
        let whose = if view.free {
            self.free_view()
        } else if view.ghost {
            self.ghost_view()
        } else if view.observer {
            self.observing(view.eyes)
        } else {
            self.whose_view(view.eyes)
        };
        let mut text = f!(
            self.lang,
            "%s — %s of %d   ·   %s\n%s / %s to switch",
            self.out_word(out.cause, out.aboard),
            self.ordinal(out.place),
            out.seats,
            whose,
            self.before_key(),
            self.after_key()
        );
        if !view.observer {
            text += "   ·   ";
            text += self.keys.word("spectate_free");
            text += " ";
            text += &if view.free {
                self.lang.t("eyes")
            } else {
                self.free_view()
            };
        }
        text + &self.last_line(view.free, view.following, !view.observer, view.ghost)
    }

    /// The watcher's line while the match goes on (the Godot game's watching_text).
    pub fn watching(&self, view: &ViewLine) -> String {
        let named = self.results_name(view.eyes, true);
        if view.observer {
            return f!(
                self.lang,
                "Watching   ·   %s\n%s / %s to switch",
                f!(self.lang, "watching %s", &named),
                self.before_key(),
                self.after_key()
            );
        }
        let whose = if view.free {
            if view.following {
                f!(self.lang, "following %s", &named)
            } else {
                self.free_view()
            }
        } else if view.ghost {
            self.ghost_view()
        } else {
            f!(self.lang, "through %s's eyes", &named)
        };
        let text = f!(
            self.lang,
            "Watching   ·   %s\n%s / %s to switch   ·   %s %s",
            whose,
            self.before_key(),
            self.after_key(),
            self.keys.word("spectate_free"),
            if view.free {
                self.lang.t("eyes")
            } else {
                self.free_view()
            }
        );
        text + &self.last_line(view.free, view.following, true, view.ghost)
    }

    fn last_line(&self, free: bool, following: bool, offered: bool, ghost: bool) -> String {
        let mut keys = Vec::new();
        if free {
            keys.push(self.follow(following));
        }
        if offered {
            keys.push(self.ghost(ghost));
        }
        if keys.is_empty() {
            String::new()
        } else {
            format!("\n{}", keys.join("   ·   "))
        }
    }

    /// Where a seat is, as the plate over its readouts names it: the room it is in, else the deck it stands on; "" for neither.
    pub fn place(&self, layout: &ShipLayout, room: i32, surface: i32) -> String {
        if room >= 0 && (room as usize) < layout.rooms.len() {
            return self.lang.titled(&layout.rooms[room as usize].name);
        }
        if surface >= 0 && (surface as usize) < layout.platforms.len() {
            return self.lang.titled(&layout.platforms[surface as usize].name);
        }
        String::new()
    }

    /// Where a seat of a snapshot is ([`Words::place`]) while its piece of her floats on her keel; "" while that piece lies over.
    pub fn seat_place(
        &self,
        layout: &ShipLayout,
        rooms: &RoomIndex,
        snapshot: &Snapshot,
        seat: &Snapshot,
        step: f64,
    ) -> String {
        if MatchState::up_of(snapshot, seat) != Up::Deck as i32 {
            return String::new();
        }
        self.place(
            layout,
            rooms.room_at(field(seat, "pos").as_vec3(), step),
            field(seat, "surface").as_i32(),
        )
    }

    /// What the prompt under the crosshair says a Grab press would do: take a bonus in reach, let go of the prop in the hands, or grab one; empty for nothing.
    pub fn grab(
        &self,
        press: &Pressed,
        snapshot: &Snapshot,
        layout: &ShipLayout,
        bonus_rules: Option<&BonusRules>,
    ) -> String {
        let key = self.keys.word("grab");
        if press.aboard != -1 {
            if let Some(rules) = bonus_rules {
                let bonuses = field(snapshot, "bonuses").as_records();
                let kind = field(&bonuses[press.aboard as usize], "kind").as_i32();
                let title = self.lang.t(&rules.kinds[kind as usize].title);
                return f!(self.lang, "%s — take %s", key, title);
            }
        }
        if press.let_go != -1 {
            let prop = self.lang.with_article(&prop_name(layout, press.let_go));
            return f!(self.lang, "%s — let go of the %s", key, prop);
        }
        if press.prop != -1 {
            let prop = self.lang.with_article(&prop_name(layout, press.prop));
            return f!(self.lang, "%s — grab the %s", key, prop);
        }
        String::new()
    }

    /// The prompt while pressing on would climb out of the water: forward held.
    pub fn climb(&self) -> String {
        f!(self.lang, "Hold %s to climb", self.keys.word("move_up"))
    }

    /// The prompt on a face too steep to stand on, where Grab held scrambles (ADR 0106).
    pub fn scramble(&self) -> String {
        f!(self.lang, "Hold %s to scramble", self.keys.word("grab"))
    }

    /// The prompt while a Grab press would catch a railing or a deck edge (ADR 0106).
    pub fn catch_hold(&self) -> String {
        f!(self.lang, "%s — catch hold", self.keys.word("grab"))
    }

    /// The prompt while hanging by a railing or a deck edge (ADR 0106).
    pub fn let_go_hold(&self) -> String {
        f!(self.lang, "%s — let go", self.keys.word("grab"))
    }
}

/// How the local seat went out, for its spectating line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutLine {
    /// How it went.
    pub cause: Cause,
    /// Its place.
    pub place: i32,
    /// Of how many seats.
    pub seats: usize,
    /// It went out aboard: the cold got it.
    pub aboard: bool,
}

/// Which view the eye is in (the client's cameras), for the spectating and watching lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewLine {
    /// The seat whose eyes the view is in, or watched.
    pub eyes: i32,
    /// The observer camera (`--observer`).
    pub observer: bool,
    /// The free camera.
    pub free: bool,
    /// The free camera following the seat watched.
    pub following: bool,
    /// The ghost.
    pub ghost: bool,
}

/// Whether the keys' hints are up at a tick: through the countdown and [`HINT_SECONDS`] past it; never with no countdown.
pub fn hinting(tick: i32, countdown: i32) -> bool {
    countdown > 0 && tick < countdown + Ticks::from_seconds(HINT_SECONDS)
}

/// The bonuses a seat holds, a run of one kind counted as one: each kind in the order held, with how many of it in a row.
pub fn held(bonuses: &[Arc<BonusKind>]) -> Vec<(Arc<BonusKind>, i32)> {
    let mut held: Vec<(Arc<BonusKind>, i32)> = Vec::new();
    for kind in bonuses {
        match held.last_mut() {
            Some((last, count)) if same_kind(last, kind) => *count += 1,
            _ => held.push((kind.clone(), 1)),
        }
    }
    held
}

/// Whether two bonus kinds are one: the same rules' kind, or one of the same file.
pub fn same_kind(a: &Arc<BonusKind>, b: &Arc<BonusKind>) -> bool {
    Arc::ptr_eq(a, b) || (a.resource_path == b.resource_path && a.title == b.title)
}

/// A prop's name in words: its kind's ("lifebuoy", "deck chair"), in English — the key its translation is found by.
pub fn prop_name(layout: &ShipLayout, prop: i32) -> String {
    layout.props[prop as usize].kind.replace('_', " ")
}
