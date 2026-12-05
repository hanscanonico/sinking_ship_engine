//! A typed hint of what happened on a tick. Presentation may announce or animate one; it never
//! infers state from one — the snapshot is the truth (D5). Holed is the iceberg striking:
//! where, the match's SinkSchedule says. CellFlooding, CellFull, WaterSpilling and ShipGone are
//! the physics' (SinkTimeline): a cell takes its first water or is full, water first passes an
//! opening over a low wall or down a stair, and she is wholly under; the physics announces
//! PlungeBegan too, as her deck goes under, ShipLurching and ShipLurched by §5b.4's lurch rule,
//! BoatsUseless as one side's lifeboats stand too high to lower — a label, never a rule — and
//! AirTrapped and AirVented as a cell's air is trapped under its ceiling and a pocket's air let
//! out; from SH31 what gives way: an opening or a wall's panel starts to leak, or gives way, a
//! funnel creaks and falls, her generator stops or runs again, her lights go out, a cell's
//! water drowns its lamps, her hull creaks under its bending; from SH32 Grounded as her hull
//! first touches the bottom; and from SH33 HullHinging as a hinge starts at a weak spot of
//! hers, HullParted as her hull parts there. KnockedDown is a rule's: a falling funnel landing
//! on a body (Hazards, D12); PropAfloat too: a prop its cell's water lifts off its floor;
//! Bowled: a staggered body running into another and knocking it off its feet (Movement, §6);
//! the props' (#273): a seat grabbing one, letting go of it, and a landed shove knocking it
//! loose; and the bonuses' (#307): one coming aboard on the plan (BonusPlan), a seat taking
//! one, a seat's Double life spent as its cold meter ran out, and one lost to the sea (#311).
//!
//! Ported from the C# `SimEvent.cs`.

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

/// What ToDict() carries, one row per key in its order (SnapshotField).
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

/// The kinds the physics' events are announced as, by SinkTimeline's kind (Physics).
const PHYSICS_KINDS: [EventKind; 22] = [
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
];

/// C# `SimEvent.EventKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum EventKind {
    #[default]
    SeatOut = 0,
    MatchEnded = 1,
    Vaulted = 2,
    Fell = 3,
    Landed = 4,
    ShoveLanded = 5,
    ShipLurching = 6,
    ShipLurched = 7,
    PlatformCollapsing = 8,
    PlatformCollapsed = 9,
    RailingBroke = 10,
    PlungeBegan = 11,
    EnteredWater = 12,
    ClimbedOut = 13,
    KnockedBackIn = 14,
    PropHit = 15,
    PropLost = 16,
    Holed = 17,
    CellFlooding = 18,
    CellFull = 19,
    WaterSpilling = 20,
    ShipGone = 21,
    BoatsUseless = 22,
    AirTrapped = 23,
    AirVented = 24,
    OpeningLeaking = 25,
    OpeningGaveWay = 26,
    FunnelStraining = 27,
    FunnelFalling = 28,
    PowerLost = 29,
    PowerBack = 30,
    LightsOut = 31,
    LampsDrowned = 32,
    HullStressed = 33,
    KnockedDown = 34,
    Grounded = 35,
    HullHinging = 36,
    HullParted = 37,
    PropAfloat = 38,
    Bowled = 39,
    PropGrabbed = 40,
    PropLetGo = 41,
    KnockedLoose = 42,
    BonusCame = 43,
    BonusTaken = 44,
    DoubleLifeSpent = 45,
    BonusLost = 46,
}

impl EventKind {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 47;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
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
            _ => None,
        }
    }
}

/// A typed hint of what happened on a tick. Presentation may announce or animate one; it never infers state from one — the snapshot is the truth (D5). Holed is the iceberg striking: where, the match's SinkSchedule says. CellFlooding, CellFull, WaterSpilling and ShipGone are the physics' (SinkTimeline): a cell takes its first water or is full, water first passes an opening over a low wall or down a stair, and she is wholly under; the physics announces PlungeBegan too, as her deck goes under, ShipLurching and ShipLurched by §5b.4's lurch rule, BoatsUseless as one side's lifeboats stand too high to lower — a label, never a rule — and AirTrapped and AirVented as a cell's air is trapped under its ceiling and a pocket's air let out; from SH31 what gives way: an opening or a wall's panel starts to leak, or gives way, a funnel creaks and falls, her generator stops or runs again, her lights go out, a cell's water drowns its lamps, her hull creaks under its bending; from SH32 Grounded as her hull first touches the bottom; and from SH33 HullHinging as a hinge starts at a weak spot of hers, HullParted as her hull parts there. KnockedDown is a rule's: a falling funnel landing on a body (Hazards, D12); PropAfloat too: a prop its cell's water lifts off its floor; Bowled: a staggered body running into another and knocking it off its feet (Movement, §6); the props' (#273): a seat grabbing one, letting go of it, and a landed shove knocking it loose; and the bonuses' (#307): one coming aboard on the plan (BonusPlan), a seat taking one, a seat's Double life spent as its cold meter ran out, and one lost to the sea (#311).
#[derive(Clone, Debug)]
pub struct SimEvent {
    pub kind: EventKind,
    pub tick: i32,
    /// SeatOut: who went out. MatchEnded: the winner, or -1 for a draw. Vaulted: who tipped over a railing. Fell: who went off an edge. Landed: who came down. ShoveLanded: the shover. EnteredWater: who started swimming. ClimbedOut: who stood up out of the sea. KnockedBackIn: the climber a shove sent back. PropHit: the seat a prop ran into. RailingBroke: the seat whose vault broke the span, or -1. KnockedDown: the seat a funnel landed on. Bowled: the seat knocked off its feet. PropGrabbed, PropLetGo, KnockedLoose: the seat that took the prop, or held it. BonusTaken: the seat that took it. DoubleLifeSpent: the seat whose meter filled again. The sinking's events, PropAfloat, PropLost, BonusCame and BonusLost: -1.
    pub seat: i32,
    pub place: i32,
    pub cause: player_state::Cause,
    /// SeatOut: the seat whose shove last landed on the one going out — or that shoved the crate credited — or -1. KnockedBackIn, KnockedLoose: the shover.
    pub credit: i32,
    /// SeatOut: the crate that last ran into the one going out, or -1. PropHit, PropAfloat, PropLost, PropGrabbed, PropLetGo, KnockedLoose: the prop. RailingBroke: the crate that broke the span, or -1. By its index in the layout's props.
    pub prop: i32,
    /// Landed: the surface it came down on. ClimbedOut: the surface it stands on.
    pub surface: i32,
    /// Landed: the ticks of stagger the drop cost.
    pub stagger_ticks: i32,
    /// ShoveLanded: the seat the shove hit. Bowled: the seat that ran into it.
    pub target: i32,
    /// ShipLurching, ShipLurched: the heel the lurch swings by, signed as the pose's.
    pub heel_deg: f64,
    /// PlatformCollapsing, PlatformCollapsed: the name of the platforms giving way.
    pub platform: String,
    /// RailingBroke: the layout's railing, by index.
    pub railing: i32,
    /// CellFlooding, CellFull, LampsDrowned: the cell, by name. WaterSpilling, OpeningLeaking, OpeningGaveWay: the opening, or the wall's panel. BoatsUseless: the side, port or starboard. FunnelStraining, FunnelFalling, KnockedDown: the funnel. PowerLost, PowerBack: her generator.
    pub cell: String,
    /// BonusCame, BonusTaken, DoubleLifeSpent, BonusLost: the bonus's kind, by its index among the bonus rules' kinds (BonusRules.kinds).
    pub bonus: i32,
    /// BonusCame, BonusTaken, BonusLost: the bonus spot it lies at, by its index in the layout's bonus spots.
    pub spot: i32,
}

impl SimEvent {
    /// How many kinds of event there are.
    pub const KIND_COUNT: i32 = 47;

    /// What ToDict() carries, one row per key in its order (SnapshotField).
    /// C#: `static readonly IReadOnlyList<SnapshotField.Row> Fields`.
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

    /// C# defaults: byCrate = -1.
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

    pub fn shove_landed(event_tick: i32, shover: i32, hit: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::ShoveLanded, event_tick, shover);
        made.target = hit;
        made
    }

    /// What the sinking announces of an event on a tick: its telegraph starting when telegraph says so, else its happening.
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

    /// The iceberg striking the ship on a tick.
    pub fn holed(event_tick: i32) -> SimEvent {
        SimEvent::new(EventKind::Holed, event_tick, -1)
    }

    /// What the physics announces at a tick: a kind of SinkTimeline's, naming something; a lurch swinging her by a heel.
    /// C# defaults: heel = 0.0.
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

    /// The match breaking a railing (SH10): a vault by a seat, or a crate running into it.
    pub fn railing_broke(event_tick: i32, broken: i32, by: i32, by_crate: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::RailingBroke, event_tick, by);
        made.railing = broken;
        made.prop = by_crate;
        made
    }

    /// A funnel landing on a seat (Hazards).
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

    /// A seat knocked off its feet by another, a staggered body running into it (Movement).
    pub fn bowled(event_tick: i32, bowled_seat: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::Bowled, event_tick, bowled_seat);
        made.target = by;
        made
    }

    /// A crate lifted off its floor by its cell's water (Hazards).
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

    /// A seat taking a prop in its hands (#273).
    pub fn prop_grabbed(event_tick: i32, taking: i32, taken: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::PropGrabbed, event_tick, taking);
        made.prop = taken;
        made
    }

    /// A seat letting go of the prop it holds.
    pub fn prop_let_go(event_tick: i32, holding: i32, held: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::PropLetGo, event_tick, holding);
        made.prop = held;
        made
    }

    /// A seat's shove knocking a prop out of another's hands.
    pub fn knocked_loose(event_tick: i32, holding: i32, held: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::KnockedLoose, event_tick, holding);
        made.prop = held;
        made.credit = by;
        made
    }

    /// A bonus of a kind coming aboard at a bonus spot (#307).
    pub fn bonus_came(event_tick: i32, kind: i32, at: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusCame, event_tick, -1);
        made.bonus = kind;
        made.spot = at;
        made
    }

    /// A seat taking the bonus of a kind lying at a bonus spot.
    pub fn bonus_taken(event_tick: i32, taking: i32, kind: i32, at: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusTaken, event_tick, taking);
        made.bonus = kind;
        made.spot = at;
        made
    }

    /// The bonus of a kind a seat has filling its cold meter again as it ran out in the sea: its Double life spent.
    pub fn double_life_spent(event_tick: i32, spending: i32, kind: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::DoubleLifeSpent, event_tick, spending);
        made.bonus = kind;
        made
    }

    /// The bonus of a kind lying at a bonus spot lost to the sea (#311).
    pub fn bonus_lost(event_tick: i32, kind: i32, at: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusLost, event_tick, -1);
        made.bonus = kind;
        made.spot = at;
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

    /// The event an entry — a ToDict() of one, as a snapshot carries it — is, again.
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
