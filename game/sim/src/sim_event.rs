//! A typed hint of what happened on a tick. Presentation may announce or animate one; it never
//! infers state from one: the snapshot is the truth.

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

/// What happened on a tick: a hint for presentation, never state (the snapshot is the truth).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum EventKind {
    #[default]
    SeatOut = 0,
    MatchEnded = 1,
    Vaulted = 2,
    Fell = 3,
    Landed = 4,
    ShoveLanded = 5,
    /// A lurch is coming: its warning.
    ShipLurching = 6,
    ShipLurched = 7,
    /// A platform is about to stop being a surface: its warning.
    PlatformCollapsing = 8,
    PlatformCollapsed = 9,
    RailingBroke = 10,
    /// Her main deck goes under: the plunge begins, her last minutes.
    PlungeBegan = 11,
    /// A seat started swimming.
    EnteredWater = 12,
    /// A seat stood up out of the sea.
    ClimbedOut = 13,
    /// A shove sent a climber back into the sea.
    KnockedBackIn = 14,
    /// A prop ran into a seat.
    PropHit = 15,
    /// A prop went into the sea, or with what it hung on.
    PropLost = 16,
    /// The iceberg strikes; where, the match's SinkSchedule says.
    Holed = 17,
    /// A cell takes its first water.
    CellFlooding = 18,
    CellFull = 19,
    /// Water first passes an opening over a low wall, or down a stair or hatch.
    WaterSpilling = 20,
    /// She is wholly under the sea.
    ShipGone = 21,
    /// One side's lifeboats stand too high to lower: a label, never a rule.
    BoatsUseless = 22,
    /// A cell's air is trapped under its ceiling.
    AirTrapped = 23,
    /// A pocket's air is let out.
    AirVented = 24,
    /// An opening or a wall's panel starts to leak.
    OpeningLeaking = 25,
    /// An opening or a wall's panel gives way.
    OpeningGaveWay = 26,
    /// A funnel creaks: the warning of its fall.
    FunnelStraining = 27,
    FunnelFalling = 28,
    /// Her generator stops.
    PowerLost = 29,
    /// Her generator runs again.
    PowerBack = 30,
    /// She is dark: nothing lights her.
    LightsOut = 31,
    /// A cell's water reaches its lamps.
    LampsDrowned = 32,
    /// Her hull creaks, its bending past `stressed_share` of its strength.
    HullStressed = 33,
    /// A falling funnel landed on a body.
    KnockedDown = 34,
    /// Her hull first touches the bottom.
    Grounded = 35,
    /// A hinge starts at a weak spot.
    HullHinging = 36,
    /// Her hull parts at a hinge.
    HullParted = 37,
    /// Its cell's water lifted a prop off its floor.
    PropAfloat = 38,
    /// A staggered body ran into another and knocked it off its feet.
    Bowled = 39,
    PropGrabbed = 40,
    PropLetGo = 41,
    /// A landed shove knocked a held prop loose.
    KnockedLoose = 42,
    /// A bonus came aboard on the plan (BonusPlan).
    BonusCame = 43,
    BonusTaken = 44,
    /// A seat's Double life spent as its cold meter ran out.
    DoubleLifeSpent = 45,
    /// A bonus lost to the sea.
    BonusLost = 46,
    /// A landed shove knocked a bonus out of its seat's hands: it lies loose, or floats.
    BonusKnockedLoose = 47,
    /// A seat going out dropped a bonus it had where it was.
    BonusDropped = 48,
    /// A slide tackle knocked a seat over (ADR 0109): `seat` the one tackled, `target` the tackler.
    Tackled = 49,
    /// A shove from a braced stance landed as a kick (ADR 0109): `seat` the kicker, `target` the
    /// one kicked.
    Kicked = 50,
    /// A swimmer's shove reached up and pulled a seat toward the sea (Undertow, ADR 0109): `seat`
    /// the one pulled, `target` the swimmer.
    PulledIn = 51,
}

impl EventKind {
    /// How many values it has (C#'s `...Count` beside an enum): one past the last.
    pub const COUNT: i32 = EventKind::PulledIn as i32 + 1;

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
            47 => Some(EventKind::BonusKnockedLoose),
            48 => Some(EventKind::BonusDropped),
            49 => Some(EventKind::Tackled),
            50 => Some(EventKind::Kicked),
            51 => Some(EventKind::PulledIn),
            _ => None,
        }
    }
}

/// A typed hint of what happened on a tick. Presentation may announce or animate one; it never
/// infers state from one: the snapshot is the truth.
#[derive(Clone, Debug)]
pub struct SimEvent {
    pub kind: EventKind,
    pub tick: i32,
    /// The seat the event is about: who went out, won (-1 a draw), vaulted, fell, shoved, took or
    /// held a prop or bonus, was knocked down or bowled; -1 for the sinking's own events.
    pub seat: i32,
    pub place: i32,
    pub cause: player_state::Cause,
    /// SeatOut: the seat whose shove last landed on the one going out — or that shoved the crate credited — or -1. KnockedBackIn, KnockedLoose, BonusKnockedLoose: the shover.
    pub credit: i32,
    /// SeatOut: the crate that last ran into the one going out, or -1. PropHit, PropAfloat, PropLost, PropGrabbed, PropLetGo, KnockedLoose: the prop. RailingBroke: the crate that broke the span, or -1. By its index in the layout's props.
    pub prop: i32,
    /// Landed: the surface it came down on. ClimbedOut: the surface it stands on.
    pub surface: i32,
    /// Landed: the ticks of stagger the drop cost.
    pub stagger_ticks: i32,
    /// ShoveLanded, Kicked: the seat the shove hit. Bowled: the seat that ran into it. Tackled:
    /// the tackler. PulledIn: the swimmer that pulled.
    pub target: i32,
    /// ShipLurching, ShipLurched: the heel the lurch swings by, signed as the pose's.
    pub heel_deg: f64,
    /// PlatformCollapsing, PlatformCollapsed: the name of the platforms giving way.
    pub platform: String,
    /// RailingBroke: the layout's railing, by index.
    pub railing: i32,
    /// CellFlooding, CellFull, LampsDrowned: the cell, by name. WaterSpilling, OpeningLeaking, OpeningGaveWay: the opening, or the wall's panel. BoatsUseless: the side, port or starboard. FunnelStraining, FunnelFalling, KnockedDown: the funnel. PowerLost, PowerBack: her generator.
    pub cell: String,
    /// BonusCame, BonusTaken, DoubleLifeSpent, BonusLost, BonusKnockedLoose, BonusDropped: the bonus's kind, by its index among the bonus rules' kinds (BonusRules.kinds).
    pub bonus: i32,
    /// BonusCame, BonusTaken, BonusLost: the bonus spot it lies at, by its index in the layout's bonus spots; -1 for one loose or afloat.
    pub spot: i32,
}

impl SimEvent {
    /// How many kinds of event there are.
    pub const KIND_COUNT: i32 = EventKind::COUNT;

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

    /// A seat knocked over by another's slide tackle.
    pub fn tackled(event_tick: i32, pin: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::Tackled, event_tick, pin);
        made.target = by;
        made
    }

    /// A shove from a braced stance landed as a kick.
    pub fn kicked(event_tick: i32, kicker: i32, hit: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::Kicked, event_tick, kicker);
        made.target = hit;
        made
    }

    /// A seat pulled toward the sea by a swimmer's shove.
    pub fn pulled_in(event_tick: i32, pin: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::PulledIn, event_tick, pin);
        made.target = by;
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

    /// The match breaking a railing: a vault by a seat, or a crate running into it.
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

    /// A seat taking a prop in its hands.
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

    /// A bonus of a kind coming aboard at a bonus spot.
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

    /// The bonus of a kind lying at a bonus spot lost to the sea.
    pub fn bonus_lost(event_tick: i32, kind: i32, at: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusLost, event_tick, -1);
        made.bonus = kind;
        made.spot = at;
        made
    }

    /// A seat's shove knocking a bonus of a kind out of another's hands.
    pub fn bonus_knocked_loose(event_tick: i32, holding: i32, kind: i32, by: i32) -> SimEvent {
        let mut made = SimEvent::new(EventKind::BonusKnockedLoose, event_tick, holding);
        made.bonus = kind;
        made.credit = by;
        made
    }

    /// A seat going out dropping a bonus of a kind it had.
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
