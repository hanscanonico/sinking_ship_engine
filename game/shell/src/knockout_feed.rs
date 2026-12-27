//! The feed of who went out and which bonuses came; fed every stepped tick's events, none twice.

use sim::bonus_kind::BonusKind;
use sim::match_sim::MatchSim;
use sim::room_index::RoomIndex;
use sim::sim_event::{EventKind, SimEvent};
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{field, Snapshot};
use sim::surfaces::Surfaces;

use crate::feed_text;
use crate::hud_text::Words;
use crate::language::Language;

/// A newer line pushes the oldest off.
pub const MAX_LINES: usize = 4;

pub const LINE_SECONDS: f32 = 5.0;

pub const FADE_SECONDS: f32 = 1.0;

/// How far toward white a bonus's line is written from its kind's mark.
pub const INK_LIGHTER: f32 = 0.3;

/// Metres: feet this near a surface went out standing on it.
pub const STOOD: f64 = 0.02;

#[derive(Clone, Debug, PartialEq)]
pub struct FeedLine {
    pub text: String,
    /// Linear RGBA; `None` for the feed's own.
    pub ink: Option<[f32; 4]>,
    /// Seconds.
    pub age: f32,
}

impl FeedLine {
    pub fn opacity(&self) -> f32 {
        ((LINE_SECONDS - self.age) / FADE_SECONDS).clamp(0.0, 1.0)
    }
}

pub fn ink(kind: &BonusKind) -> [f32; 4] {
    let mark = [kind.mark.x as f32, kind.mark.y as f32, kind.mark.z as f32];
    let lift = |c: f32| c + (1.0 - c) * INK_LIGHTER;
    [lift(mark[0]), lift(mark[1]), lift(mark[2]), 1.0]
}

#[derive(Default)]
pub struct KnockoutFeed {
    lines: Vec<FeedLine>,
    names: Vec<String>,
    own_seat: i32,
    set: bool,
    rooms: Option<RoomIndex>,
}

impl KnockoutFeed {
    /// Nothing to post until [`KnockoutFeed::setup`].
    pub fn new() -> KnockoutFeed {
        KnockoutFeed {
            own_seat: -1,
            ..KnockoutFeed::default()
        }
    }

    /// A watcher (-1) has every seat named as the results do.
    pub fn setup(&mut self, words: &Words, seats: i32) {
        let own = words.seats.local;
        let names = (0..seats)
            .map(|seat| words.results_name(seat, own < 0))
            .collect();
        self.setup_named(names, own);
    }

    pub fn setup_named(&mut self, names: Vec<String>, own_seat: i32) {
        self.names = names;
        self.own_seat = own_seat;
        self.set = true;
        self.rooms = None;
        self.clear();
    }

    /// Oldest first.
    pub fn lines(&self) -> &[FeedLine] {
        &self.lines
    }

    /// The lines it showed at a moment gone back to (a replay's seek).
    pub fn put(&mut self, lines: Vec<FeedLine>) {
        self.lines = lines;
    }

    /// Without its sim, no bonus come is posted and no seat is out aboard.
    pub fn add(
        &mut self,
        words: &Words,
        sim: Option<&MatchSim>,
        snapshot: &Snapshot,
        events: &[SimEvent],
    ) {
        if !self.set {
            return;
        }
        for event in events {
            if let Some((text, kind)) = self.told(words.lang, sim, snapshot, event) {
                self.post(text, kind.map(ink));
            }
        }
    }

    /// An event's line, and the bonus kind that inks it; None of one the feed does not tell.
    fn told<'a>(
        &mut self,
        lang: &Language,
        sim: Option<&'a MatchSim>,
        snapshot: &Snapshot,
        event: &SimEvent,
    ) -> Option<(String, Option<&'a BonusKind>)> {
        let kinds = sim.and_then(|sim| sim.config.bonus_rules.as_ref());
        let kinds = kinds.map(|rules| &rules.kinds);
        let bonus = || Some(&kinds?[event.bonus as usize]);
        let aboard = event.kind == EventKind::SeatOut
            && sim.is_some_and(|sim| self.out_aboard(sim, snapshot, event.seat));
        let (names, own) = (&self.names, self.own_seat);
        let in_it = |other: i32| own >= 0 && (event.seat == own || other == own);
        let (seat, target, credit) = (event.seat, event.target, event.credit);
        match event.kind {
            EventKind::SeatOut => {
                let text = feed_text::out(lang, names, seat, credit, own, event.cause, aboard);
                Some((text, None))
            }
            EventKind::BonusCame => {
                let kind = bonus()?;
                let layout = &sim?.config.ship;
                let spot = usize::try_from(event.spot).ok();
                let text = match spot.and_then(|spot| layout.bonus_spots.get(spot)) {
                    Some(spot) => {
                        let room = usize::try_from(spot.room).ok();
                        let room = room.and_then(|room| layout.rooms.get(room));
                        feed_text::came(lang, kind, room.map_or("", |room| &room.name))
                    }
                    None => feed_text::came_loose(lang, kind),
                };
                Some((text, Some(kind)))
            }
            // Only those the own seat is in: two bots trading a bonus never fill it (ADR 0113).
            EventKind::BonusTaken if in_it(seat) => {
                let kind = bonus()?;
                Some((feed_text::taken(lang, names, seat, own, kind), Some(kind)))
            }
            EventKind::BonusKnockedLoose if in_it(credit) => {
                let kind = bonus()?;
                let text = feed_text::knocked_loose(lang, names, seat, credit, own, kind);
                Some((text, Some(kind)))
            }
            EventKind::BonusDropped => {
                let kind = bonus()?;
                Some((feed_text::dropped(lang, names, seat, own, kind), Some(kind)))
            }
            // Only the own seat's: a crowd's kicks never push its seats out off it (ADR 0112).
            EventKind::Tackled | EventKind::Kicked | EventKind::PulledIn if in_it(target) => {
                type Gives = fn(&BonusKind) -> bool;
                let (text, gives): (_, Gives) = match event.kind {
                    EventKind::Tackled => (
                        feed_text::tackled(lang, names, seat, target, own),
                        BonusKind::gives_tackle,
                    ),
                    EventKind::Kicked => (
                        feed_text::kicked(lang, names, seat, target, own),
                        BonusKind::gives_kick,
                    ),
                    _ => (
                        feed_text::pulled_in(lang, names, seat, target, own),
                        BonusKind::gives_undertow,
                    ),
                };
                let kind = kinds.and_then(|kinds| kinds.iter().find(|kind| gives(kind)));
                Some((text, kind.map(|kind| &**kind)))
            }
            _ => None,
        }
    }

    pub fn tick(&mut self, seconds: f32) {
        for line in &mut self.lines {
            line.age += seconds;
        }
        self.lines.retain(|line| line.age < LINE_SECONDS);
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    fn post(&mut self, text: String, ink: Option<[f32; 4]>) {
        self.lines.push(FeedLine {
            text,
            ink,
            age: 0.0,
        });
        while self.lines.len() > MAX_LINES {
            self.lines.remove(0);
        }
    }

    /// Out in one of her rooms or on a deck the water reached: the cold, not the sea (SeatRoom).
    fn out_aboard(&mut self, sim: &MatchSim, snapshot: &Snapshot, seat: i32) -> bool {
        let Some(seats) = snapshot.get("seats") else {
            return false;
        };
        let seats = seats.as_records();
        if seat < 0
            || seat as usize >= seats.len()
            || !field(&seats[seat as usize], "out").as_bool()
        {
            return false;
        }
        let mine = &seats[seat as usize];
        let feet = field(mine, "pos").as_vec3();
        if sim.surfaces.borrow().under(feet, STOOD, -1) != Surfaces::NONE {
            return true;
        }
        let rooms = self
            .rooms
            .get_or_insert_with(|| RoomIndex::new(sim.config.ship.clone()));
        let step = sim.config.rules.step_height;
        if rooms.room_at(feet, step) != -1 {
            return true;
        }
        let pose = sim
            .schedule
            .pose_at(field(snapshot, "tick").as_i32())
            .of_piece(field(mine, "piece").as_i32());
        pose.cell_at(feet) != CellMap::NONE && rooms.room_around(feet, step) != -1
    }
}
