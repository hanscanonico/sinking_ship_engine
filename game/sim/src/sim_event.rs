//! A hint of what happened on a tick: presentation never infers state from one, the snapshot does.

use crate::player_state;
use crate::sink_event::EventKind as SinkKind;
use crate::sink_event::SinkEvent;
use crate::snapshot_field;
use crate::snapshot_field::field;
use crate::snapshot_field::Kind;
use crate::snapshot_field::Row;
use crate::snapshot_field::SnapValue;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;

/// One row per key of ToDict(), in its order (SnapshotField).
pub(crate) static EVENT_FIELDS: [Row; 16] = [
    Row::new("kind", Kind::Int),
    Row::new("tick", Kind::Int),
    Row::new("seat", Kind::Int),
    Row::new("place", Kind::Int),
    Row::new("cause", Kind::Int),
    Row::new("credit", Kind::Int),
    Row::new("surface", Kind::Int),
    Row::new("stagger_ticks", Kind::Int).keyed("stagger"),
    Row::new("target", Kind::Int),
    Row::new("heel_deg", Kind::Degrees).keyed("heel"),
    Row::new("platform", Kind::Name),
    Row::new("railing", Kind::Int),
    Row::new("prop", Kind::Int),
    Row::new("cell", Kind::Name),
    Row::new("bonus", Kind::Int),
    Row::new("spot", Kind::Int),
];

/// Indexed by SinkTimeline's kind (Physics).
const PHYSICS_KINDS: [EventKind; 24] = [
    EventKind::CellFlooding,
    EventKind::CellFull,
    EventKind::WaterSpilling,
    EventKind::ShipGone,
    EventKind::PlungeBegan,
    EventKind::ShipLurching,
    EventKind::ShipLurched,
    EventKind::BoatsUseless,
    EventKind::AirTrapped,
    EventKind::AirVented,
    EventKind::OpeningLeaking,
    EventKind::OpeningGaveWay,
    EventKind::FunnelStraining,
    EventKind::FunnelFalling,
    EventKind::PowerLost,
    EventKind::PowerBack,
    EventKind::LightsOut,
    EventKind::LampsDrowned,
    EventKind::HullStressed,
    EventKind::Grounded,
    EventKind::HullHinging,
    EventKind::HullParted,
    EventKind::RoomStraining,
    EventKind::RoomBurst,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum EventKind {
    #[default]
    SeatOut = 0,
    MatchEnded = 1,
    Vaulted = 2,
    Fell = 3,
    Landed = 4,
    ShoveLanded = 5,
    /// The warning.
    ShipLurching = 6,
    ShipLurched = 7,
    /// The warning.
    PlatformCollapsing = 8,
    PlatformCollapsed = 9,
    RailingBroke = 10,
    /// Her main deck goes under: her last minutes.
    PlungeBegan = 11,
    EnteredWater = 12,
    ClimbedOut = 13,
    /// A shove sent a climber back into the sea.
    KnockedBackIn = 14,
    PropHit = 15,
    /// Into the sea, or with what it hung on.
    PropLost = 16,
    Holed = 17,
    CellFlooding = 18,
    CellFull = 19,
    /// Water first passes an opening over a low wall, or down a stair or hatch.
    WaterSpilling = 20,
    ShipGone = 21,
    /// One side's lifeboats stand too high to lower: a label, never a rule.
    BoatsUseless = 22,
    AirTrapped = 23,
    AirVented = 24,
    /// An opening or a wall's panel.
    OpeningLeaking = 25,
    OpeningGaveWay = 26,
    /// The warning of its fall.
    FunnelStraining = 27,
    FunnelFalling = 28,
    PowerLost = 29,
    PowerBack = 30,
    LightsOut = 31,
    LampsDrowned = 32,
    /// Bending past `stressed_share` of her strength.
    HullStressed = 33,
    /// A falling funnel landed on a body.
    KnockedDown = 34,
    Grounded = 35,
    HullHinging = 36,
    HullParted = 37,
    PropAfloat = 38,
    /// A staggered body ran into another and knocked it off its feet.
    Bowled = 39,
    PropGrabbed = 40,
    PropLetGo = 41,
    KnockedLoose = 42,
    BonusCame = 43,
    BonusTaken = 44,
    /// As its cold meter ran out.
    DoubleLifeSpent = 45,
    BonusLost = 46,
    BonusKnockedLoose = 47,
    BonusDropped = 48,
    /// ADR 0109: `seat` the one tackled, `target` the tackler.
    Tackled = 49,
    /// A braced stance's shove (ADR 0109): `seat` the kicker, `target` the one kicked.
    Kicked = 50,
    /// Undertow (ADR 0109): `seat` the one pulled toward the sea, `target` the swimmer.
    PulledIn = 51,
    /// Sent by a hit or staggering, a body ran into her (ADR 0294): `stagger_ticks` those left.
    Slammed = 52,
    /// A room creaks under pressure: the warning of its burst (ADR 0311).
    RoomStraining = 53,
    /// `cell` names its opening, `heel_deg` the metres of sea that pressed on it.
    RoomBurst = 54,
    /// As play begins, bonuses lie in her low rooms (ADR 0610).
    BonusesBelow = 55,
}

impl EventKind {
    pub const COUNT: i32 = EventKind::BonusesBelow as i32 + 1;

    pub fn from_i32(value: i32) -> Option<EventKind> {
        match value {
            0 => Some(EventKind::SeatOut),
            1 => Some(EventKind::MatchEnded),
            2 => Some(EventKind::Vaulted),
            3 => Some(EventKind::Fell),
            4 => Some(EventKind::Landed),
            5 => Some(EventKind::ShoveLanded),
            6 => Some(EventKind::ShipLurching),
            7 => Some(EventKind::ShipLurched),
            8 => Some(EventKind::PlatformCollapsing),
            9 => Some(EventKind::PlatformCollapsed),
            10 => Some(EventKind::RailingBroke),
            11 => Some(EventKind::PlungeBegan),
            12 => Some(EventKind::EnteredWater),
            13 => Some(EventKind::ClimbedOut),
            14 => Some(EventKind::KnockedBackIn),
            15 => Some(EventKind::PropHit),
            16 => Some(EventKind::PropLost),
            17 => Some(EventKind::Holed),
            18 => Some(EventKind::CellFlooding),
            19 => Some(EventKind::CellFull),
            20 => Some(EventKind::WaterSpilling),
            21 => Some(EventKind::ShipGone),
            22 => Some(EventKind::BoatsUseless),
            23 => Some(EventKind::AirTrapped),
            24 => Some(EventKind::AirVented),
            25 => Some(EventKind::OpeningLeaking),
            26 => Some(EventKind::OpeningGaveWay),
            27 => Some(EventKind::FunnelStraining),
            28 => Some(EventKind::FunnelFalling),
            29 => Some(EventKind::PowerLost),
            30 => Some(EventKind::PowerBack),
            31 => Some(EventKind::LightsOut),
            32 => Some(EventKind::LampsDrowned),
            33 => Some(EventKind::HullStressed),
            34 => Some(EventKind::KnockedDown),
            35 => Some(EventKind::Grounded),
            36 => Some(EventKind::HullHinging),
            37 => Some(EventKind::HullParted),
            38 => Some(EventKind::PropAfloat),
            39 => Some(EventKind::Bowled),
            40 => Some(EventKind::PropGrabbed),
            41 => Some(EventKind::PropLetGo),
            42 => Some(EventKind::KnockedLoose),
            43 => Some(EventKind::BonusCame),
            44 => Some(EventKind::BonusTaken),
            45 => Some(EventKind::DoubleLifeSpent),
            46 => Some(EventKind::BonusLost),
            47 => Some(EventKind::BonusKnockedLoose),
            48 => Some(EventKind::BonusDropped),
            49 => Some(EventKind::Tackled),
            50 => Some(EventKind::Kicked),
            51 => Some(EventKind::PulledIn),
            52 => Some(EventKind::Slammed),
            53 => Some(EventKind::RoomStraining),
            54 => Some(EventKind::RoomBurst),
            55 => Some(EventKind::BonusesBelow),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SimEvent {
    pub kind: EventKind,
    pub tick: i32,
    /// Who it is about (MatchEnded: the winner, -1 a draw); -1 for the sinking's own events.
    pub seat: i32,
    pub place: i32,
    pub cause: player_state::Cause,
    /// SeatOut: whose shove (or shoved crate) last landed, or -1; the knocking ones: the shover.
    pub credit: i32,
    /// Index in the layout's props; SeatOut and RailingBroke: the crate that did it, or -1.
    pub prop: i32,
    pub surface: i32,
    pub stagger_ticks: i32,
    /// ShoveLanded, Kicked: the one hit; Bowled: who ran into it; Tackled, PulledIn: the doer.
    pub target: i32,
    /// Signed as the pose's.
    pub heel_deg: f64,
    pub platform: String,
    pub railing: i32,
    /// The cell, opening or panel, side, funnel or generator named, as the kind says.
    pub cell: String,
    /// Index among BonusRules.kinds.
    pub bonus: i32,
    /// Index in the layout's bonus spots; -1 for one loose or afloat.
    pub spot: i32,
}

impl SimEvent {
    pub fn fields() -> &'static [snapshot_field::Row] {
        &EVENT_FIELDS
    }

    pub fn new(event_kind: EventKind, event_tick: i32, event_seat: i32) -> Self {
        SimEvent {
            kind: event_kind,
            tick: event_tick,
            seat: event_seat,
            place: 0,
            cause: player_state::Cause::None,
            credit: -1,
            prop: -1,
            surface: Surfaces::NONE,
            stagger_ticks: 0,
            target: -1,
            heel_deg: 0.0,
            platform: String::new(),
            railing: -1,
            cell: String::new(),
            bonus: -1,
            spot: -1,
        }
    }

    /// C# default: byCrate = -1.
    pub fn seat_out(
        event_tick: i32,
        out_seat: i32,
        out_place: i32,
        out_cause: player_state::Cause,
        by: i32,
        by_crate: i32,
    ) -> SimEvent {
        let mut made = SimEvent::new(EventKind::SeatOut, event_tick, out_seat);
        made.place = out_place;
        made.cause = out_cause;
        made.credit = by;
        made.prop = by_crate;
        made
    }

    pub fn vaulted(event_tick: i32, vaulting_seat: i32) -> SimEvent {
        SimEvent::new(EventKind::Vaulted, event_tick, vaulting_seat)
    }

    pub fn fell(event_tick: i32, falling_seat: i32) -> SimEvent {
        SimEvent::new(EventKind::Fell, event_tick, falling_seat)
    }

    pub fn landed(event_tick: i32, landing_seat: i32, on_surface: i32, stagger: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::Landed, event_tick, landing_seat);
        made.surface = on_surface;
        made.stagger_ticks = stagger;
        made
    }

    pub fn slammed(event_tick: i32, seat: i32, stood_on: i32, stagger: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::Slammed, event_tick, seat);
        made.surface = stood_on;
        made.stagger_ticks = stagger;
        made
    }

    pub fn shove_landed(event_tick: i32, shover: i32, hit: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::ShoveLanded, event_tick, shover);
        made.target = hit;
        made
    }

    pub fn tackled(event_tick: i32, pin: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::Tackled, event_tick, pin);
        made.target = by;
        made
    }

    pub fn kicked(event_tick: i32, kicker: i32, hit: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::Kicked, event_tick, kicker);
        made.target = hit;
        made
    }

    pub fn pulled_in(event_tick: i32, pin: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::PulledIn, event_tick, pin);
        made.target = by;
        made
    }

    /// Its telegraph starting when `telegraph`, else its happening.
    pub fn sinking(event_tick: i32, sink_event: &SinkEvent, telegraph: bool) -> SimEvent {
        let kind = match sink_event.kind {
            SinkKind::Lurch => {
                if telegraph {
                    EventKind::ShipLurching
                } else {
                    EventKind::ShipLurched
                }
            }
            SinkKind::Collapse => {
                if telegraph {
                    EventKind::PlatformCollapsing
                } else {
                    EventKind::PlatformCollapsed
                }
            }
            SinkKind::RailingFail => EventKind::RailingBroke,
            _ => EventKind::PlungeBegan,
        };
        let mut announced = SimEvent::new(kind, event_tick, -1);
        announced.heel_deg = sink_event.heel_deg;
        announced.platform = sink_event.platform.clone();
        if sink_event.kind == SinkKind::RailingFail {
            announced.railing = sink_event.railing;
        }

        announced
    }

    pub fn holed(event_tick: i32) -> SimEvent {
        SimEvent::new(EventKind::Holed, event_tick, -1)
    }

    /// `physics_kind` is SinkTimeline's; C# default: heel = 0.0.
    pub fn physics(event_tick: i32, physics_kind: i32, named: &str, heel: f64) -> SimEvent {
        let mut made = SimEvent::new(PHYSICS_KINDS[physics_kind as usize], event_tick, -1);
        made.cell = named.to_string();
        made.heel_deg = heel;
        made
    }

    pub fn entered_water(event_tick: i32, swimming_seat: i32) -> SimEvent {
        SimEvent::new(EventKind::EnteredWater, event_tick, swimming_seat)
    }

    pub fn climbed_out(event_tick: i32, climbing_seat: i32, on_surface: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::ClimbedOut, event_tick, climbing_seat);
        made.surface = on_surface;
        made
    }

    pub fn knocked_back_in(event_tick: i32, climbing_seat: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::KnockedBackIn, event_tick, climbing_seat);
        made.credit = by;
        made
    }

    /// A vault by a seat, or a crate running into it.
    pub fn railing_broke(event_tick: i32, broken: i32, by: i32, by_crate: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::RailingBroke, event_tick, by);
        made.railing = broken;
        made.prop = by_crate;
        made
    }

    pub fn knocked_down(event_tick: i32, struck_seat: i32, funnel: &str) -> SimEvent {
        let mut made = SimEvent::new(EventKind::KnockedDown, event_tick, struck_seat);
        made.cell = funnel.to_string();
        made
    }

    pub fn prop_hit(event_tick: i32, hit_seat: i32, crate_: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::PropHit, event_tick, hit_seat);
        made.prop = crate_;
        made
    }

    pub fn bowled(event_tick: i32, bowled_seat: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::Bowled, event_tick, bowled_seat);
        made.target = by;
        made
    }

    pub fn prop_afloat(event_tick: i32, crate_: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::PropAfloat, event_tick, -1);
        made.prop = crate_;
        made
    }

    pub fn prop_lost(event_tick: i32, crate_: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::PropLost, event_tick, -1);
        made.prop = crate_;
        made
    }

    pub fn prop_grabbed(event_tick: i32, taking: i32, taken: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::PropGrabbed, event_tick, taking);
        made.prop = taken;
        made
    }

    pub fn prop_let_go(event_tick: i32, holding: i32, held: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::PropLetGo, event_tick, holding);
        made.prop = held;
        made
    }

    pub fn knocked_loose(event_tick: i32, holding: i32, held: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::KnockedLoose, event_tick, holding);
        made.prop = held;
        made.credit = by;
        made
    }

    pub fn bonus_came(event_tick: i32, kind: i32, at: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusCame, event_tick, -1);
        made.bonus = kind;
        made.spot = at;
        made
    }

    pub fn bonus_taken(event_tick: i32, taking: i32, kind: i32, at: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusTaken, event_tick, taking);
        made.bonus = kind;
        made.spot = at;
        made
    }

    pub fn double_life_spent(event_tick: i32, spending: i32, kind: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::DoubleLifeSpent, event_tick, spending);
        made.bonus = kind;
        made
    }

    pub fn bonus_lost(event_tick: i32, kind: i32, at: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusLost, event_tick, -1);
        made.bonus = kind;
        made.spot = at;
        made
    }

    pub fn bonus_knocked_loose(event_tick: i32, holding: i32, kind: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusKnockedLoose, event_tick, holding);
        made.bonus = kind;
        made.credit = by;
        made
    }

    pub fn bonus_dropped(event_tick: i32, dropping: i32, kind: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusDropped, event_tick, dropping);
        made.bonus = kind;
        made
    }

    pub fn match_ended(event_tick: i32, winner: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::MatchEnded, event_tick, winner);
        made.place = 1;
        made
    }

    pub fn to_dict(&self) -> Snapshot {
        let mut entry = Snapshot::with_capacity(EVENT_FIELDS.len());
        entry.insert("kind".into(), SnapValue::Int(self.kind as i32));
        entry.insert("tick".into(), SnapValue::Int(self.tick));
        entry.insert("seat".into(), SnapValue::Int(self.seat));
        entry.insert("place".into(), SnapValue::Int(self.place));
        entry.insert("cause".into(), SnapValue::Int(self.cause as i32));
        entry.insert("credit".into(), SnapValue::Int(self.credit));
        entry.insert("surface".into(), SnapValue::Int(self.surface));
        entry.insert("stagger".into(), SnapValue::Int(self.stagger_ticks));
        entry.insert("target".into(), SnapValue::Int(self.target));
        entry.insert("heel".into(), SnapValue::Double(self.heel_deg));
        entry.insert("platform".into(), SnapValue::Name(self.platform.clone()));
        entry.insert("railing".into(), SnapValue::Int(self.railing));
        entry.insert("prop".into(), SnapValue::Int(self.prop));
        entry.insert("cell".into(), SnapValue::Name(self.cell.clone()));
        entry.insert("bonus".into(), SnapValue::Int(self.bonus));
        entry.insert("spot".into(), SnapValue::Int(self.spot));
        entry
    }

    pub fn from_dict(entry: &Snapshot) -> SimEvent {
        let int = |key: &str| field(entry, key).as_i32();
        let mut made = SimEvent::new(
            EventKind::from_i32(int("kind")).expect("an event's kind"),
            int("tick"),
            int("seat"),
        );
        made.place = int("place");
        made.cause = player_state::Cause::from_i32(int("cause")).expect("a cause");
        made.credit = int("credit");
        made.surface = int("surface");
        made.stagger_ticks = int("stagger");
        made.target = int("target");
        made.heel_deg = field(entry, "heel").as_f64();
        made.platform = field(entry, "platform").as_name().to_string();
        made.railing = int("railing");
        made.prop = int("prop");
        made.cell = field(entry, "cell").as_name().to_string();
        made.bonus = int("bonus");
        made.spot = int("spot");
        made
    }
}
