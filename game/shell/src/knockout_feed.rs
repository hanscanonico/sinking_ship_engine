//! Who went into the sea and which bonuses came aboard or were taken, top right under the dials.
//! Fed every stepped tick's events, so a hitch never eats one and none is posted twice.

use sim::bonus_kind::BonusKind;
use sim::match_sim::MatchSim;
use sim::room_index::RoomIndex;
use sim::sim_event::{EventKind, SimEvent};
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{field, Snapshot};
use sim::surfaces::Surfaces;

use crate::feed_text;
use crate::hud_text::Words;

/// The most lines standing at once: a newer one pushes the oldest off.
pub const MAX_LINES: usize = 4;

/// How long a line stands before it is gone, in seconds.
pub const LINE_SECONDS: f32 = 5.0;

/// The last part of a line's time it fades over, in seconds.
pub const FADE_SECONDS: f32 = 1.0;

/// How far toward white a bonus's line is written from its kind's mark.
pub const INK_LIGHTER: f32 = 0.3;

/// How near its surface, in metres, the feet of a seat out are for it to have gone out standing there.
pub const STOOD: f64 = 0.02;

/// A line of the feed.
#[derive(Clone, Debug, PartialEq)]
pub struct FeedLine {
    /// What it says.
    pub text: String,
    /// Its colour, linear RGBA; `None` for the feed's own.
    pub ink: Option<[f32; 4]>,
    /// How long it has stood, seconds.
    pub age: f32,
}

impl FeedLine {
    /// How opaque it is: whole until its last second, fading to nothing.
    pub fn opacity(&self) -> f32 {
        ((LINE_SECONDS - self.age) / FADE_SECONDS).clamp(0.0, 1.0)
    }
}

/// The colour a line about a bonus kind is written in: its mark, lightened.
pub fn ink(kind: &BonusKind) -> [f32; 4] {
    let mark = [kind.mark.x as f32, kind.mark.y as f32, kind.mark.z as f32];
    let lift = |c: f32| c + (1.0 - c) * INK_LIGHTER;
    [lift(mark[0]), lift(mark[1]), lift(mark[2]), 1.0]
}

/// A power whose line the feed inks in the colour of the kind that gives it.
#[derive(Clone, Copy)]
enum Power {
    Tackle,
    Kick,
    Undertow,
}

impl Power {
    /// Whether a kind gives it.
    fn of(self, kind: &BonusKind) -> bool {
        match self {
            Power::Tackle => kind.tackle_share > 0.0,
            Power::Kick => kind.kick_mult > 1.0,
            Power::Undertow => kind.undertow_reach > 0.0,
        }
    }
}

/// The feed of a match.
#[derive(Default)]
pub struct KnockoutFeed {
    lines: Vec<FeedLine>,
    names: Vec<String>,
    own_seat: i32,
    set: bool,
    rooms: Option<RoomIndex>,
}

impl KnockoutFeed {
    /// Nothing posted, and nothing to post until [`KnockoutFeed::setup`].
    pub fn new() -> KnockoutFeed {
        KnockoutFeed {
            own_seat: -1,
            ..KnockoutFeed::default()
        }
    }

    /// A new match: the own seat (the words' local seat) is said as "You"; -1 for a watcher, every seat named as the results do.
    pub fn setup(&mut self, words: &Words, seats: i32) {
        let own = words.seats.local;
        let names = (0..seats)
            .map(|seat| words.results_name(seat, own < 0))
            .collect();
        self.setup_named(names, own);
    }

    /// A new match of named seats, the own one said as "You".
    pub fn setup_named(&mut self, names: Vec<String>, own_seat: i32) {
        self.names = names;
        self.own_seat = own_seat;
        self.set = true;
        self.rooms = None;
        self.clear();
    }

    /// The lines standing, oldest first.
    pub fn lines(&self) -> &[FeedLine] {
        &self.lines
    }

    /// Posts a line for each seat going out in a tick's events, each bonus come or dropped, and
    /// each bonus taken or knocked loose, tackle, kick or pull the own seat is in; without its sim,
    /// no bonus come is posted and no seat is out aboard.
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
                // Taken or knocked loose: only those the own seat is in, so two bots passing one
                // bonus back and forth never fill the feed (ADR 0113).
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
                // The powers' lines (ADR 0109): only those the own seat is in, so a crowd's
                // kicks and tackles never push its seats going out off the feed (ADR 0112).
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

    /// Ages every line by a frame, dropping each once it has stood its time.
    pub fn tick(&mut self, seconds: f32) {
        for line in &mut self.lines {
            line.age += seconds;
        }
        self.lines.retain(|line| line.age < LINE_SECONDS);
    }

    /// Every line taken down.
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

    /// Whether a seat out of the match lies inside one of her rooms or stands on one of her
    /// decks the water came up to: the cold put it out aboard, never overboard (the Godot
    /// game's SeatRoom.out_aboard).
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
