//! One seat's body and timers. Every field is in the snapshot: one that affects the future and is
//! missing from ToDict() is a continuation bug.

use crate::sim_math::SimMath;
use crate::snapshot_field;
use crate::snapshot_field::field;
use crate::snapshot_field::Kind;
use crate::snapshot_field::Row;
use crate::snapshot_field::SnapValue;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What ToDict() carries, one row per key in its order (SnapshotField).
pub(crate) static PLAYER_FIELDS: [Row; 40] = [
    Row::new("seat", Kind::Int),
    Row::new("piece", Kind::Int),
    Row::new("out", Kind::Bool).undigested("derived from the body, which is digested"),
    Row::new("place", Kind::Int),
    Row::new("out_tick", Kind::Int),
    Row::new("out_cause", Kind::Int),
    Row::new("pos", Kind::Lengths),
    Row::new("vel", Kind::Speeds),
    Row::new("facing", Kind::Angle),
    Row::new("surface", Kind::Int),
    Row::new("body", Kind::Int).keyed("state"),
    Row::new("fall_from", Kind::Length),
    Row::new("jumped", Kind::Bool),
    Row::new("action", Kind::Int),
    Row::new("action_ticks", Kind::Int),
    Row::new("shove_spent", Kind::Bool),
    Row::new("shove_facing", Kind::Angle),
    Row::new("charge", Kind::Int),
    Row::new("bracing", Kind::Bool),
    Row::new("stamina", Kind::Amount),
    Row::new("stamina_wait", Kind::Int),
    Row::new("exhausted", Kind::Bool),
    Row::new("stagger_ticks", Kind::Int).keyed("stagger"),
    Row::new("hitstop", Kind::Int),
    Row::new("held_vel", Kind::Speeds),
    Row::new("cold", Kind::Amount),
    Row::new("breath", Kind::Amount),
    Row::new("wet_ticks", Kind::Int),
    Row::new("shoves", Kind::Int),
    Row::new("climb_left", Kind::Int).keyed("climb"),
    Row::new("climb_to", Kind::Lengths),
    Row::new("last_hit_by", Kind::Int),
    Row::new("last_hit_at", Kind::Int),
    Row::new("last_hit_crate", Kind::Int),
    Row::new("staggered_at", Kind::Int),
    Row::new("bonuses", Kind::Ints),
    Row::new("prev_buttons", Kind::Int),
    Row::new("last_input", Kind::Ints),
    Row::new("hang", Kind::Int),
    Row::new("scrambling", Kind::Bool),
];

/// Swimming: in the sea, climbing out of it while ClimbLeft counts down.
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

/// How a seat went out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Cause {
    #[default]
    None = 0,
    /// Its meter ran out in the water, or the sea settled it once she was gone and all was under.
    Cold = 1,
    /// Inside a piece of her the tick that piece was gone, maybe dry in a hold that kept its air.
    WithHer = 2,
    /// Its breath ran out with its head under the water.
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

/// One seat's body and timers. Every field here is in the snapshot: a field that affects the future and is missing from ToDict() is a continuation bug.
#[derive(Clone, Debug)]
pub struct PlayerState {
    pub seat: i32,
    /// The piece of her hull it is on (Pieces): 0, the whole ship, until she breaks. Its points are in that piece's space — her ship space, where that piece stands.
    pub piece: i32,
    /// Ship-local; y is the feet's height above the main deck.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Radians in the ship plane, measured from +x (the bow) toward +z (starboard): the look yaw of the last frame applied.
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
    /// Ticks left frozen in a hit-stop: the body holds still and nothing it does or spends moves on, though its look still turns it.
    pub hitstop: i32,
    /// The velocity a hit-stop holds back, handed back as the stop ends.
    pub held_vel: Vec3,
    /// Seconds of swimming left before the cold puts the seat out.
    pub cold: f64,
    /// Seconds its breath holds with its head under the water before the seat drowns.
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
    /// The tick a shove last staggered this one, or -1: the guard after it runs from there (BrawlRules.stagger_guard).
    pub staggered_at: i32,
    /// The crate, by its index in the layout, that last ran into this one — under the same terms as last_hit_by, which is then the seat that shoved the crate, if any did within credit_window; -1 otherwise.
    pub last_hit_crate: i32,
    /// The bonuses it took, each by its kind's index among the bonus rules' kinds, in kind order
    /// (two of a kind listed twice), kept until it is out; a spare meter's until spent. Each adds
    /// to the rest, and each more of a kind gives less again (SeatRules, BonusKind.stack_share).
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
    /// What it hangs by (ADR 0106, `hang_holds`): 0 for nothing; a railing of the frame's layout
    /// as its index plus one; an open deck edge as minus one less four times its platform and its
    /// side. On its feet it holds on from her deck; in the air it hangs off her.
    pub hang: i32,
    /// Whether it made headway up a face past its stand limit this tick (ADR 0106): what a figure
    /// shows, decided anew from its input every tick.
    pub scrambling: bool,
}

impl PlayerState {
    /// What ToDict() carries, one row per key in its order (SnapshotField).
    /// C#: `static readonly IReadOnlyList<SnapshotField.Row> Fields`.
    pub fn fields() -> &'static [snapshot_field::Row] {
        &PLAYER_FIELDS
    }

    /// C# defaults: seatId = 0.
    pub fn new(seat_id: i32) -> Self {
        PlayerState {
            seat: seat_id,
            piece: 0,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            facing: 0.0,
            body: PlayerBody::Grounded,
            surface: Surfaces::NONE,
            fall_from: 0.0,
            jumped: false,
            action: PlayerAction::Idle,
            action_ticks: 0,
            shove_spent: false,
            shove_facing: 0.0,
            charge: 0,
            bracing: false,
            stamina: 0.0,
            stamina_wait: 0,
            exhausted: false,
            stagger_ticks: 0,
            hitstop: 0,
            held_vel: Vec3::ZERO,
            cold: 0.0,
            breath: 0.0,
            wet_ticks: 0,
            shoves: 0,
            climb_left: 0,
            climb_to: Vec3::ZERO,
            last_hit_by: -1,
            last_hit_at: -1,
            staggered_at: -1,
            last_hit_crate: -1,
            bonuses: Vec::new(),
            place: 0,
            out_tick: -1,
            out_cause: Cause::None,
            prev_buttons: 0,
            last_move: Vec2i::ZERO,
            last_look: 0,
            last_buttons: 0,
            hang: 0,
            scrambling: false,
        }
    }

    pub fn is_out(&self) -> bool {
        self.body == PlayerBody::Out
    }

    pub fn is_staggered(&self) -> bool {
        self.stagger_ticks > 0
    }

    pub fn is_charged(&self) -> bool {
        self.charge > 0
    }

    pub fn is_frozen(&self) -> bool {
        self.hitstop > 0
    }

    pub fn is_climbing(&self) -> bool {
        self.climb_left > 0
    }

    /// Whether it hangs by a railing or a deck edge (ADR 0106), pulling itself up or not.
    pub fn is_hanging(&self) -> bool {
        self.hang != 0
    }

    /// The shove or the crate that sent this body no longer counts as what moves it.
    pub fn forget_hit(&mut self) {
        self.last_hit_by = -1;
        self.last_hit_crate = -1;
    }

    /// Whether this body braces against something coming at it along a direction: braced, with that inside the front arc of arcDeg either side of its facing.
    pub fn braced_against(&self, direction: Vec2, arc_deg: f64) -> bool {
        self.bracing
            && SimMath::abs(Vec2::from_angle(self.facing).angle_to(-direction))
                <= SimMath::deg_to_rad(arc_deg)
    }

    /// Freezes this body for some ticks — a longer stop already running wins — holding a velocity back until the stop ends; with no stop it moves at once.
    pub fn freeze(&mut self, velocity: Vec3, ticks: i32) {
        self.hitstop = SimMath::max_i32(self.hitstop, ticks);
        if self.is_frozen() {
            self.held_vel = velocity;
            self.vel = Vec3::ZERO;
        } else {
            self.vel = velocity;
        }
    }

    /// Takes a bonus of a kind, by its index among the bonus rules' kinds: one more of that kind beside those it has, kept in their kinds' order (Godot's bsearch for the place after the last of that kind).
    pub fn add_bonus(&mut self, kind: i32) {
        let mut at = 0;
        while at < self.bonuses.len() && self.bonuses[at] <= kind {
            at += 1;
        }

        self.bonuses.insert(at, kind);
    }

    /// Spends one of its bonuses of a kind, which it has.
    pub fn spend_bonus(&mut self, kind: i32) {
        let at = self
            .bonuses
            .iter()
            .position(|bonus| *bonus == kind)
            .expect("spends a bonus it has");
        self.bonuses.remove(at);
    }

    /// The seat's entry in a snapshot, made as long as its table at once: one is made for every seat at every tick.
    pub fn to_dict(&self) -> Snapshot {
        let mut entry = Snapshot::with_capacity(PLAYER_FIELDS.len());
        entry.insert("seat".into(), SnapValue::Int(self.seat));
        entry.insert("piece".into(), SnapValue::Int(self.piece));
        entry.insert("out".into(), SnapValue::Bool(self.is_out()));
        entry.insert("place".into(), SnapValue::Int(self.place));
        entry.insert("out_tick".into(), SnapValue::Int(self.out_tick));
        entry.insert("out_cause".into(), SnapValue::Int(self.out_cause as i32));
        entry.insert("pos".into(), SnapValue::Vec3(self.pos));
        entry.insert("vel".into(), SnapValue::Vec3(self.vel));
        entry.insert("facing".into(), SnapValue::Double(self.facing));
        entry.insert("surface".into(), SnapValue::Int(self.surface));
        entry.insert("state".into(), SnapValue::Int(self.body as i32));
        entry.insert("fall_from".into(), SnapValue::Double(self.fall_from));
        entry.insert("jumped".into(), SnapValue::Bool(self.jumped));
        entry.insert("action".into(), SnapValue::Int(self.action as i32));
        entry.insert("action_ticks".into(), SnapValue::Int(self.action_ticks));
        entry.insert("shove_spent".into(), SnapValue::Bool(self.shove_spent));
        entry.insert("shove_facing".into(), SnapValue::Double(self.shove_facing));
        entry.insert("charge".into(), SnapValue::Int(self.charge));
        entry.insert("bracing".into(), SnapValue::Bool(self.bracing));
        entry.insert("stamina".into(), SnapValue::Double(self.stamina));
        entry.insert("stamina_wait".into(), SnapValue::Int(self.stamina_wait));
        entry.insert("exhausted".into(), SnapValue::Bool(self.exhausted));
        entry.insert("stagger".into(), SnapValue::Int(self.stagger_ticks));
        entry.insert("hitstop".into(), SnapValue::Int(self.hitstop));
        entry.insert("held_vel".into(), SnapValue::Vec3(self.held_vel));
        entry.insert("cold".into(), SnapValue::Double(self.cold));
        entry.insert("breath".into(), SnapValue::Double(self.breath));
        entry.insert("wet_ticks".into(), SnapValue::Int(self.wet_ticks));
        entry.insert("shoves".into(), SnapValue::Int(self.shoves));
        entry.insert("climb".into(), SnapValue::Int(self.climb_left));
        entry.insert("climb_to".into(), SnapValue::Vec3(self.climb_to));
        entry.insert("last_hit_by".into(), SnapValue::Int(self.last_hit_by));
        entry.insert("last_hit_at".into(), SnapValue::Int(self.last_hit_at));
        entry.insert("last_hit_crate".into(), SnapValue::Int(self.last_hit_crate));
        entry.insert("staggered_at".into(), SnapValue::Int(self.staggered_at));
        entry.insert(
            "bonuses".into(),
            SnapValue::Ints(Arc::new(self.bonuses.clone())),
        );
        entry.insert("prev_buttons".into(), SnapValue::Int(self.prev_buttons));
        entry.insert(
            "last_input".into(),
            SnapValue::Ints(Arc::new(vec![
                self.last_move.x,
                self.last_move.y,
                self.last_look,
                self.last_buttons,
            ])),
        );
        entry.insert("hang".into(), SnapValue::Int(self.hang));
        entry.insert("scrambling".into(), SnapValue::Bool(self.scrambling));
        entry
    }

    pub fn from_dict(entry: &Snapshot) -> PlayerState {
        let int = |key: &str| field(entry, key).as_i32();
        let mut player = PlayerState::new(int("seat"));
        player.piece = int("piece");
        player.place = int("place");
        player.out_tick = int("out_tick");
        player.out_cause = Cause::from_i32(int("out_cause")).expect("a cause");
        player.pos = field(entry, "pos").as_vec3();
        player.vel = field(entry, "vel").as_vec3();
        player.facing = field(entry, "facing").as_f64();
        player.surface = int("surface");
        player.body = PlayerBody::from_i32(int("state")).expect("a body");
        player.fall_from = field(entry, "fall_from").as_f64();
        player.jumped = field(entry, "jumped").as_bool();
        player.action = PlayerAction::from_i32(int("action")).expect("an action");
        player.action_ticks = int("action_ticks");
        player.shove_spent = field(entry, "shove_spent").as_bool();
        player.shove_facing = field(entry, "shove_facing").as_f64();
        player.charge = int("charge");
        player.bracing = field(entry, "bracing").as_bool();
        player.stamina = field(entry, "stamina").as_f64();
        player.stamina_wait = int("stamina_wait");
        player.exhausted = field(entry, "exhausted").as_bool();
        player.stagger_ticks = int("stagger");
        player.hitstop = int("hitstop");
        player.held_vel = field(entry, "held_vel").as_vec3();
        player.cold = field(entry, "cold").as_f64();
        player.breath = field(entry, "breath").as_f64();
        player.wet_ticks = int("wet_ticks");
        player.shoves = int("shoves");
        player.climb_left = int("climb");
        player.climb_to = field(entry, "climb_to").as_vec3();
        player.last_hit_by = int("last_hit_by");
        player.last_hit_at = int("last_hit_at");
        player.last_hit_crate = int("last_hit_crate");
        player.staggered_at = int("staggered_at");
        player.bonuses = field(entry, "bonuses").as_ints().to_vec();
        player.prev_buttons = int("prev_buttons");
        let last_input = field(entry, "last_input").as_ints();
        player.last_move = Vec2i::new(last_input[0], last_input[1]);
        player.last_look = last_input[2];
        player.last_buttons = last_input[3];
        player.hang = int("hang");
        player.scrambling = field(entry, "scrambling").as_bool();
        player
    }
}
