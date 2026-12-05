//! One seat's body and timers. Every field here is in the snapshot (D5): a field that affects
//! the future and is missing from ToDict() is a continuation bug.
//!
//! Ported from the C# `PlayerState.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::snapshot_field;
use crate::snapshot_field::Snapshot;
use crate::snapshot_field::SnapshotField;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;

/// Swimming: in the sea (SH5), climbing out of it while ClimbLeft counts down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum PlayerBody {
    #[default]
    Grounded = 0,
    Airborne = 1,
    Swimming = 2,
    Out = 3,
}

impl PlayerBody {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 4;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<PlayerBody> {
        match value {
            0 => Some(PlayerBody::Grounded),
            1 => Some(PlayerBody::Airborne),
            2 => Some(PlayerBody::Swimming),
            3 => Some(PlayerBody::Out),
            _ => None,
        }
    }
}

/// Charge: the shove held past charge_threshold, until it is released.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum PlayerAction {
    #[default]
    Idle = 0,
    Windup = 1,
    Active = 2,
    Recovery = 3,
    Charge = 4,
}

impl PlayerAction {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 5;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<PlayerAction> {
        match value {
            0 => Some(PlayerAction::Idle),
            1 => Some(PlayerAction::Windup),
            2 => Some(PlayerAction::Active),
            3 => Some(PlayerAction::Recovery),
            4 => Some(PlayerAction::Charge),
            _ => None,
        }
    }
}

/// How a seat went out. Cold: its meter ran out in the water, or the sea settled it by the cold once she was gone and every surface was under (MatchVerdict.by_the_cold). WithHer: it was inside a piece of her on the tick that piece was gone (MatchVerdict.gone_with) — dry, maybe, in a hold that kept its air all the way down. Drowned: its breath ran out with its head under the water (#861).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Cause {
    #[default]
    None = 0,
    Cold = 1,
    WithHer = 2,
    Drowned = 3,
}

impl Cause {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 4;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Cause> {
        match value {
            0 => Some(Cause::None),
            1 => Some(Cause::Cold),
            2 => Some(Cause::WithHer),
            3 => Some(Cause::Drowned),
            _ => None,
        }
    }
}

/// One seat's body and timers. Every field here is in the snapshot (D5): a field that affects the future and is missing from ToDict() is a continuation bug.
#[derive(Clone, Debug)]
pub struct PlayerState {
    pub seat: i32,
    /// The piece of her hull it is on (Pieces, SH33): 0, the whole ship, until she breaks. Its points are in that piece's space — her ship space, where that piece stands.
    pub piece: i32,
    /// Ship-local; y is the feet's height above the main deck.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Radians in the ship plane, measured from +x (the bow) toward +z (starboard): the look yaw of the last frame applied (D14).
    pub facing: f64,
    pub body: PlayerBody,
    pub surface: i32,
    /// While airborne, the highest the feet have been since leaving a surface — or, after a jump, the height it left from: a landing staggers by the drop from here.
    pub fall_from: f64,
    /// Whether this time in the air began with a jump: it steers a little, and its landing forgives the jump's own height.
    pub jumped: bool,
    pub action: PlayerAction,
    /// Ticks spent in the current action phase.
    pub action_ticks: i32,
    /// Whether this shove's active window has already landed.
    pub shove_spent: bool,
    /// Where this shove goes, in the facing's radians: set as its active window starts.
    pub shove_facing: f64,
    /// Ticks the shove was held for, from the press, once it became a charge (capped at charge_full); kept through the charged shove's active window, 0 otherwise.
    pub charge: i32,
    /// Planted: rooted, and a shove into the front arc loses brace_reduction.
    pub bracing: bool,
    pub stamina: f64,
    /// Ticks left before stamina starts to come back.
    pub stamina_wait: i32,
    /// Run dry: no brace and no charge until stamina is full again.
    pub exhausted: bool,
    pub stagger_ticks: i32,
    /// Ticks left frozen in a hit-stop: the body holds still and nothing it does or spends moves on, though its look still turns it (D12).
    pub hitstop: i32,
    /// The velocity a hit-stop holds back, handed back as the stop ends.
    pub held_vel: Vec3,
    /// Seconds of swimming left before the cold puts the seat out.
    pub cold: f64,
    /// Seconds its breath holds with its head under the water before the seat drowns (#861).
    pub breath: f64,
    /// Ticks it has swum, all match: of seats out on one tick with as much cold left, the drier places higher (MatchVerdict.place).
    pub wet_ticks: i32,
    /// The shoves it has landed on a seat, all match: what places it higher when those seats have swum as long as well.
    pub shoves: i32,
    /// Ticks of a climb out of the sea left; 0 when not climbing.
    pub climb_left: i32,
    /// Where the climb puts the feet, standing.
    pub climb_to: Vec3,
    /// The seat whose shove last landed on this one, until this body moves under its own input again on deck — through a swim, until it regains one; -1 otherwise.
    pub last_hit_by: i32,
    /// The tick that shove landed on, or -1.
    pub last_hit_at: i32,
    /// The tick a shove last staggered this one, or -1: the guard after it runs from there (BrawlRules.stagger_guard, #776).
    pub staggered_at: i32,
    /// The crate, by its index in the layout, that last ran into this one — under the same terms as last_hit_by, which is then the seat that shoved the crate, if any did within credit_window; -1 otherwise (SH10).
    pub last_hit_crate: i32,
    /// The bonuses it took (#307), each by its kind's index among the bonus rules' kinds, in their kinds' order — two of one kind listed twice — kept until it is out, and one that gives a spare cold meter until that is spent; empty for none. A bonus taken adds to those it has, replacing none — any number, of any kind — and each further one of a kind gives more again, by less each time (SeatRules, BonusKind.stack_share).
    pub bonuses: Vec<i32>,
    /// 0 while still in; the shared finishing place once out.
    pub place: i32,
    pub out_tick: i32,
    pub out_cause: Cause,
    pub prev_buttons: i32,
    /// The last frame applied, repeated when a tick's frame is missing.
    pub last_move: Vec2i,
    pub last_look: i32,
    pub last_buttons: i32,
}

impl PlayerState {
    /// What ToDict() carries, one row per key in its order (SnapshotField).
    /// C#: `static readonly IReadOnlyList<SnapshotField.Row> Fields`.
    pub fn fields() -> &'static [snapshot_field::Row] {
        todo!()
    }

    /// C# defaults: seatId = 0.
    pub fn new(seat_id: i32) -> Self {
        todo!()
    }

    pub fn is_out(&self) -> bool {
        todo!()
    }

    pub fn is_staggered(&self) -> bool {
        todo!()
    }

    pub fn is_charged(&self) -> bool {
        todo!()
    }

    pub fn is_frozen(&self) -> bool {
        todo!()
    }

    pub fn is_climbing(&self) -> bool {
        todo!()
    }

    /// The shove or the crate that sent this body no longer counts as what moves it.
    pub fn forget_hit(&mut self) {
        todo!()
    }

    /// Whether this body braces against something coming at it along a direction: braced, with that inside the front arc of arcDeg either side of its facing.
    pub fn braced_against(&self, direction: Vec2, arc_deg: f64) -> bool {
        todo!()
    }

    /// Freezes this body for some ticks — a longer stop already running wins — holding a velocity back until the stop ends; with no stop it moves at once.
    pub fn freeze(&mut self, velocity: Vec3, ticks: i32) {
        todo!()
    }

    /// Takes a bonus of a kind, by its index among the bonus rules' kinds: one more of that kind beside those it has, kept in their kinds' order (Godot's bsearch for the place after the last of that kind).
    pub fn add_bonus(&mut self, kind: i32) {
        todo!()
    }

    /// Spends one of its bonuses of a kind, which it has.
    pub fn spend_bonus(&mut self, kind: i32) {
        todo!()
    }

    /// The seat's entry in a snapshot, made as long as its table at once: one is made for every seat at every tick.
    pub fn to_dict(&self) -> Snapshot {
        todo!()
    }

    pub fn from_dict(entry: &Snapshot) -> PlayerState {
        todo!()
    }
}
