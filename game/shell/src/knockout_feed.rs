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

/// Its line is inked in the colour of the kind that gives it.
#[derive(Clone, Copy)]
enum Power {
    Tackle,
    Kick,
    Undertow,
}

impl Power {
    fn of(self, kind: &BonusKind) -> bool {
        match self {
            Power::Tackle => kind.gives_tackle(),
            Power::Kick => kind.gives_kick(),
            Power::Undertow => kind.gives_undertow(),
        }
    }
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
        let lang = words.lang;
        let bonus_rules = sim.and_then(|sim| sim.config.bonus_rules.clone());
        for event in events {
            match event.kind {
                EventKind::SeatOut => {
                    let aboard = sim.is_some_and(|sim| self.out_aboard(sim, snapshot, event.seat));
                    let text = feed_text::out(
                        lang,
                        &self.names,
                        event.seat,
                        event.credit,
                        self.own_seat,
                        event.cause,
                        aboard,
                    );
                    self.post(text, None);
                }
                EventKind::BonusCame => {
                    let (Some(rules), Some(sim)) = (&bonus_rules, sim) else {
                        continue;
                    };
                    let kind = &rules.kinds[event.bonus as usize];
                    let layout = &sim.config.ship;
                    let Some(spot) = usize::try_from(event.spot)
                        .ok()
                        .and_then(|spot| layout.bonus_spots.get(spot))
                    else {
                        self.post(feed_text::came_loose(lang, kind), Some(ink(kind)));
                        continue;
                    };
                    let room = spot.room;
                    let named = if room >= 0 && (room as usize) < layout.rooms.len() {
                        layout.rooms[room as usize].name.as_str()
                    } else {
                        ""
                    };
                    self.post(feed_text::came(lang, kind, named), Some(ink(kind)));
                }
                // Only those the own seat is in: two bots trading a bonus never fill it (ADR 0113).
                EventKind::BonusTaken => {
                    let Some(rules) = &bonus_rules else {
                        continue;
                    };
                    if self.own_seat < 0 || event.seat != self.own_seat {
                        continue;
                    }
                    let kind = &rules.kinds[event.bonus as usize];
                    let text = feed_text::taken(lang, &self.names, event.seat, self.own_seat, kind);
                    self.post(text, Some(ink(kind)));
                }
                EventKind::BonusKnockedLoose => {
                    let Some(rules) = &bonus_rules else {
                        continue;
                    };
                    if self.own_seat < 0
                        || (event.seat != self.own_seat && event.credit != self.own_seat)
                    {
                        continue;
                    }
                    let kind = &rules.kinds[event.bonus as usize];
                    let text = feed_text::knocked_loose(
                        lang,
                        &self.names,
                        event.seat,
                        event.credit,
                        self.own_seat,
                        kind,
                    );
                    self.post(text, Some(ink(kind)));
                }
                EventKind::BonusDropped => {
                    let Some(rules) = &bonus_rules else {
                        continue;
                    };
                    let kind = &rules.kinds[event.bonus as usize];
                    let text =
                        feed_text::dropped(lang, &self.names, event.seat, self.own_seat, kind);
                    self.post(text, Some(ink(kind)));
                }
                // Only the own seat's: a crowd's kicks never push its seats out off it (ADR 0112).
                EventKind::Tackled | EventKind::Kicked | EventKind::PulledIn => {
                    if self.own_seat < 0
                        || (event.seat != self.own_seat && event.target != self.own_seat)
                    {
                        continue;
                    }
                    let (text, power) = match event.kind {
                        EventKind::Tackled => (
                            feed_text::tackled(
                                lang,
                                &self.names,
                                event.seat,
                                event.target,
                                self.own_seat,
                            ),
                            Power::Tackle,
                        ),
                        EventKind::Kicked => (
                            feed_text::kicked(
                                lang,
                                &self.names,
                                event.seat,
                                event.target,
                                self.own_seat,
                            ),
                            Power::Kick,
                        ),
                        _ => (
                            feed_text::pulled_in(
                                lang,
                                &self.names,
                                event.seat,
                                event.target,
                                self.own_seat,
                            ),
                            Power::Undertow,
                        ),
                    };
                    let inked = bonus_rules
                        .as_ref()
                        .and_then(|rules| rules.kinds.iter().find(|kind| power.of(kind)))
                        .map(|kind| ink(kind));
                    self.post(text, inked);
                }
                _ => {}
            }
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
