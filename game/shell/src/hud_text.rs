//! What the HUD says, from the snapshot and nothing else.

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
use crate::keys::{Action, KeyWords};
use crate::language::Language;

/// Seconds "Go!" stays up once the countdown is over.
pub const GO_SECONDS: f64 = 0.8;

/// Seconds the keys' hints stay up once the countdown is over.
pub const HINT_SECONDS: f64 = 6.0;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seats {
    /// MatchLoop.LocalSeat: 0 offline; -1 for a watcher.
    pub local: i32,
    /// `None` for You and the bots.
    pub names: Option<Vec<String>>,
    /// A server's match (ADR 0120): nothing pauses, so the pause key is said as the menu's.
    pub online: bool,
}

impl Seats {
    /// As recorded: its player's own, or nobody's where it was watched.
    pub fn replayed(watched: bool) -> Seats {
        if watched {
            Seats::watching()
        } else {
            Seats::offline()
        }
    }

    pub fn offline() -> Seats {
        Seats {
            local: 0,
            names: None,
            online: false,
        }
    }

    pub fn watching() -> Seats {
        Seats {
            local: -1,
            names: None,
            online: false,
        }
    }
}

/// A control: "F / left click", "shove".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub keys: String,
    pub action: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Words<'a> {
    pub lang: &'a Language,
    /// As bound on the device last used.
    pub keys: &'a KeyWords,
    pub seats: &'a Seats,
}

impl<'a> Words<'a> {
    pub fn new(lang: &'a Language, keys: &'a KeyWords, seats: &'a Seats) -> Words<'a> {
        Words { lang, keys, seats }
    }

    /// "WASD move  ·  Space jump  ·  …  ·  Esc pause" ("Esc menu" online, where nothing pauses).
    pub fn controls(&self) -> String {
        let said: Vec<String> = self
            .hints()
            .iter()
            .map(|hint| format!("{} {}", hint.keys, hint.action))
            .collect();
        said.join("  ·  ")
    }

    pub fn hints(&self) -> Vec<Hint> {
        let lang = self.lang;
        let hint = |keys: &str, action: &str| Hint {
            keys: keys.to_string(),
            action: lang.t(action),
        };
        vec![
            hint(&self.moving(), "move"),
            hint(self.keys.word(Action::Jump), "jump"),
            hint(self.keys.both(Action::Shove), "shove"),
            hint(self.keys.both(Action::Brace), "brace"),
            hint(self.keys.word(Action::Grab), "grab"),
            hint(
                self.keys.word(Action::Pause),
                if self.seats.online { "menu" } else { "pause" },
            ),
        ]
    }

    /// "WASD", "Up Left Down Right", "Left stick".
    pub fn moving(&self) -> String {
        let ways = [
            Action::MoveUp,
            Action::MoveLeft,
            Action::MoveDown,
            Action::MoveRight,
        ]
        .map(|action| self.keys.word(action));
        let letters = ways.iter().all(|way| way.chars().count() == 1);
        if self.keys.pad {
            ways[0].to_string()
        } else {
            ways.join(if letters { "" } else { " " })
        }
    }

    fn before_key(&self) -> &str {
        self.keys.word(Action::SpectatePrevious)
    }

    fn after_key(&self) -> &str {
        self.keys.word(Action::SpectateNext)
    }

    /// Said ahead, as the pause lists it: "Q / E to switch once you are out".
    pub fn switch_once_out(&self) -> String {
        f!(
            self.lang,
            "%s / %s to switch once you are out",
            self.before_key(),
            self.after_key()
        )
    }

    /// "Seats left 2 / 3".
    pub fn seats_left(&self, seats: &[Arc<Snapshot>]) -> String {
        let left = seats
            .iter()
            .filter(|seat| !field(seat, "out").as_bool())
            .count();
        f!(self.lang, "Seats left %d / %d", left, seats.len())
    }

    /// Whole seconds left, then "Go!" for a moment, else nothing.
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

    pub fn goal(&self, playing: bool) -> String {
        self.lang.t(if playing {
            "Stay aboard as long as she floats."
        } else {
            "They stay aboard as long as she floats."
        })
    }

    /// Out aboard and not by her or the water: the cold put it out.
    fn out_word(&self, cause: Cause, aboard: bool) -> String {
        self.lang.t(match cause {
            Cause::WithHer => "Sunk",
            Cause::Drowned => "Drowned",
            _ if aboard => "Frozen",
            _ => "Overboard",
        })
    }

    pub fn ordinal(&self, place: i32) -> String {
        self.lang.ordinal(place)
    }

    /// Its own where the match names them, else You on the local seat and Bot N for the rest.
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

    /// Watched, Bot 1 on from the first (the Unity game's ResultsText.SeatName).
    pub fn results_name(&self, seat: i32, watched: bool) -> String {
        if watched && self.seats.names.is_none() {
            f!(self.lang, "Bot %d", seat + 1)
        } else {
            self.seat_name(seat)
        }
    }

    /// How the match is seen: "through Bot 3's eyes", "following Bot 3", "free camera", "ghost".
    pub fn viewing(&self, view: &ViewLine) -> String {
        let named = self.results_name(view.eyes, self.seats.local < 0);
        if view.free {
            return if view.following {
                f!(self.lang, "following %s", &named)
            } else if view.no_floor {
                self.lang.t("free camera (no floor for a ghost here)")
            } else {
                self.free_view()
            };
        }
        if view.ghost {
            return self.ghost_view();
        }
        let whose = match (view.eyes == self.seats.local, view.observer) {
            (true, true) => self.lang.t("watching you"),
            (true, false) => self.lang.t("through your own eyes"),
            (false, true) => f!(self.lang, "watching %s", &named),
            (false, false) => f!(self.lang, "through %s's eyes", &named),
        };
        if view.out {
            f!(self.lang, "%s (out)", &whose)
        } else {
            whose
        }
    }

    fn free_view(&self) -> String {
        self.lang.t("free camera")
    }

    /// Q and E, the free eye's own keys, fly it until it follows a seat.
    fn switching(&self, view: &ViewLine) -> String {
        let flies = !self.keys.pad && (self.before_key() == "Q" || self.after_key() == "E");
        if view.free && !view.following && flies {
            self.lang.t("Q / E fly down and up")
        } else {
            f!(
                self.lang,
                "%s / %s to switch",
                self.before_key(),
                self.after_key()
            )
        }
    }

    /// The view's keys, and what each does as it is seen now.
    pub fn view_keys(&self, view: &ViewLine) -> String {
        let mut keys = self.switching(view);
        if !view.observer {
            keys += "   ·   ";
            keys += self.keys.word(Action::SpectateFree);
            keys += " ";
            keys += &if view.free {
                self.lang.t("eyes")
            } else {
                self.free_view()
            };
        }
        keys + &self.last_line(view.free, view.following, !view.observer, view.ghost)
    }

    /// A watcher's, as the pause lists them.
    pub fn watching_controls(&self) -> String {
        let keys = self.view_keys(&ViewLine::default());
        format!("{keys}   ·   {}", self.follow(false))
    }

    pub fn follow(&self, following: bool) -> String {
        format!(
            "{} {}",
            self.keys.word(Action::SpectateFollow),
            self.lang.t(if following { "let go" } else { "follow" })
        )
    }

    fn ghost_view(&self) -> String {
        self.lang.t("ghost")
    }

    pub fn ghost(&self, ghost: bool) -> String {
        format!(
            "{} {}",
            self.keys.word(Action::SpectateGhost),
            self.lang.t(if ghost { "eyes" } else { "ghost" })
        )
    }

    /// The Godot game's spectating_text.
    pub fn spectating_from(&self, out: &OutLine, view: &ViewLine) -> String {
        let said = f!(
            self.lang,
            "%s — %s of %d   ·   %s",
            self.out_word(out.cause, out.aboard),
            self.ordinal(out.place),
            out.seats,
            self.viewing(view)
        );
        format!("{said}\n{}", self.view_keys(view))
    }

    /// The Godot game's watching_text.
    pub fn watching(&self, view: &ViewLine) -> String {
        let said = f!(self.lang, "Watching   ·   %s", self.viewing(view));
        format!("{said}\n{}", self.view_keys(view))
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

    /// The lift a seat rides, else the room it is in, else the deck it stands on; "" for none.
    pub fn place(&self, layout: &ShipLayout, room: i32, surface: i32) -> String {
        if let Some(lift) = layout.lift_under(surface) {
            // Not which of those abreast: "first-class lift, port".
            let kind = lift.name.split(", ").next().unwrap_or_default();
            return self.lang.titled(kind);
        }
        if room >= 0 && (room as usize) < layout.rooms.len() {
            return self.lang.titled(&layout.rooms[room as usize].name);
        }
        if surface >= 0 && (surface as usize) < layout.platforms.len() {
            return self.lang.titled(&layout.platforms[surface as usize].name);
        }
        String::new()
    }

    /// "" while the seat's piece of her lies over off her keel.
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

    /// Take a bonus in reach, let go of the prop in the hands, or grab one; empty for nothing.
    pub fn grab(
        &self,
        press: &Pressed,
        snapshot: &Snapshot,
        layout: &ShipLayout,
        bonus_rules: Option<&BonusRules>,
    ) -> String {
        let key = self.keys.word(Action::Grab);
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

    pub fn climb(&self) -> String {
        f!(
            self.lang,
            "Hold %s to climb",
            self.keys.word(Action::MoveUp)
        )
    }

    /// On a face too steep to stand on (ADR 0106).
    pub fn scramble(&self) -> String {
        f!(
            self.lang,
            "Hold %s to scramble",
            self.keys.word(Action::Grab)
        )
    }

    pub fn catch_hold(&self) -> String {
        f!(self.lang, "%s — catch hold", self.keys.word(Action::Grab))
    }

    pub fn let_go_hold(&self) -> String {
        f!(self.lang, "%s — let go", self.keys.word(Action::Grab))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutLine {
    pub cause: Cause,
    pub place: i32,
    /// Of how many seats.
    pub seats: usize,
    /// It went out aboard: the cold got it.
    pub aboard: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewLine {
    pub eyes: i32,
    /// `--observer`.
    pub observer: bool,
    /// The seat of `eyes` is out.
    pub out: bool,
    pub free: bool,
    pub following: bool,
    pub ghost: bool,
    /// Free only since a ghost was asked for and had nowhere to stand.
    pub no_floor: bool,
}

/// Through the countdown and [`HINT_SECONDS`] past it; never with no countdown.
pub fn hinting(tick: i32, countdown: i32) -> bool {
    countdown > 0 && tick < countdown + Ticks::from_seconds(HINT_SECONDS)
}

/// A run of one kind counted as one: each kind in the order held, with how many in a row.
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

/// The same rules' kind, or one of the same file.
fn same_kind(a: &Arc<BonusKind>, b: &Arc<BonusKind>) -> bool {
    Arc::ptr_eq(a, b) || (a.resource_path == b.resource_path && a.title == b.title)
}

/// Its kind's ("deck chair"), in English: the key its translation is found by.
fn prop_name(layout: &ShipLayout, prop: i32) -> String {
    layout.props[prop as usize].kind.replace('_', " ")
}
