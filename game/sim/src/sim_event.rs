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
//! Ported from the C# `SimEvent.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::player_state;
use crate::sink_event::SinkEvent;
use crate::snapshot_field;
use crate::snapshot_field::Snapshot;
use crate::snapshot_field::SnapshotField;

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
        todo!()
    }

    pub fn new(event_kind: EventKind, event_tick: i32, event_seat: i32) -> Self {
        todo!()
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
        todo!()
    }

    pub fn vaulted(event_tick: i32, vaulting_seat: i32) -> SimEvent {
        todo!()
    }

    pub fn fell(event_tick: i32, falling_seat: i32) -> SimEvent {
        todo!()
    }

    pub fn landed(event_tick: i32, landing_seat: i32, on_surface: i32, stagger: i32) -> SimEvent {
        todo!()
    }

    pub fn shove_landed(event_tick: i32, shover: i32, hit: i32) -> SimEvent {
        todo!()
    }

    /// What the sinking announces of an event on a tick: its telegraph starting when telegraph says so, else its happening.
    pub fn sinking(event_tick: i32, sink_event: &SinkEvent, telegraph: bool) -> SimEvent {
        todo!()
    }

    /// The iceberg striking the ship on a tick.
    pub fn holed(event_tick: i32) -> SimEvent {
        todo!()
    }

    /// What the physics announces at a tick: a kind of SinkTimeline's, naming something; a lurch swinging her by a heel.
    /// C# defaults: heel = 0.0.
    pub fn physics(event_tick: i32, physics_kind: i32, named: &str, heel: f64) -> SimEvent {
        todo!()
    }

    pub fn entered_water(event_tick: i32, swimming_seat: i32) -> SimEvent {
        todo!()
    }

    pub fn climbed_out(event_tick: i32, climbing_seat: i32, on_surface: i32) -> SimEvent {
        todo!()
    }

    pub fn knocked_back_in(event_tick: i32, climbing_seat: i32, by: i32) -> SimEvent {
        todo!()
    }

    /// The match breaking a railing (SH10): a vault by a seat, or a crate running into it.
    pub fn railing_broke(event_tick: i32, broken: i32, by: i32, by_crate: i32) -> SimEvent {
        todo!()
    }

    /// A funnel landing on a seat (Hazards).
    pub fn knocked_down(event_tick: i32, struck_seat: i32, funnel: &str) -> SimEvent {
        todo!()
    }

    pub fn prop_hit(event_tick: i32, hit_seat: i32, crate_: i32) -> SimEvent {
        todo!()
    }

    /// A seat knocked off its feet by another, a staggered body running into it (Movement).
    pub fn bowled(event_tick: i32, bowled_seat: i32, by: i32) -> SimEvent {
        todo!()
    }

    /// A crate lifted off its floor by its cell's water (Hazards).
    pub fn prop_afloat(event_tick: i32, crate_: i32) -> SimEvent {
        todo!()
    }

    pub fn prop_lost(event_tick: i32, crate_: i32) -> SimEvent {
        todo!()
    }

    /// A seat taking a prop in its hands (#273).
    pub fn prop_grabbed(event_tick: i32, taking: i32, taken: i32) -> SimEvent {
        todo!()
    }

    /// A seat letting go of the prop it holds.
    pub fn prop_let_go(event_tick: i32, holding: i32, held: i32) -> SimEvent {
        todo!()
    }

    /// A seat's shove knocking a prop out of another's hands.
    pub fn knocked_loose(event_tick: i32, holding: i32, held: i32, by: i32) -> SimEvent {
        todo!()
    }

    /// A bonus of a kind coming aboard at a bonus spot (#307).
    pub fn bonus_came(event_tick: i32, kind: i32, at: i32) -> SimEvent {
        todo!()
    }

    /// A seat taking the bonus of a kind lying at a bonus spot.
    pub fn bonus_taken(event_tick: i32, taking: i32, kind: i32, at: i32) -> SimEvent {
        todo!()
    }

    /// The bonus of a kind a seat has filling its cold meter again as it ran out in the sea: its Double life spent.
    pub fn double_life_spent(event_tick: i32, spending: i32, kind: i32) -> SimEvent {
        todo!()
    }

    /// The bonus of a kind lying at a bonus spot lost to the sea (#311).
    pub fn bonus_lost(event_tick: i32, kind: i32, at: i32) -> SimEvent {
        todo!()
    }

    pub fn match_ended(event_tick: i32, winner: i32) -> SimEvent {
        todo!()
    }

    pub fn to_dict(&self) -> Snapshot {
        todo!()
    }

    /// The event an entry — a ToDict() of one, as a snapshot carries it — is, again.
    pub fn from_dict(entry: &Snapshot) -> SimEvent {
        todo!()
    }
}
