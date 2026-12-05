//! A bot is a player (D10): it reads a BotView and answers an InputFrame, nothing more, rolling
//! only its own stream. It plays §7's intents. Every think_period ticks one arbiter picks what
//! it does: the first of the urgent intents whose reason holds, else the best scored of the
//! rest, the one it has kept unless another beats it by its profile's hysteresis. Every tick in
//! between it steers toward that intent's goal and turns its look toward what matters, no
//! faster than its turn rate. Urgent first: SwimOut, in the sea, for the nearest way out it can
//! reach; Flee, its open deck giving way, for its refuge; ClimbOut, its floor within
//! climb_margin_m of the sea or its way to its refuge dipping under, for its refuge (BotRefuge)
//! — wading out when every dry way leads only to floors going under; Ride, a lurch telegraphed
//! or under way; Recover, water or an open edge within its margin on a deck tilted past the
//! grip angle toward it; Brace, a seat facing it that could be winding up a shove that would
//! land, on the read brace_read gives; Guard, a seat in the sea within guard_range_m. Then
//! scored — the hunt and the line-up for more, the more of the ship's decks are under water:
//! SeekHigh, LineUp, Hunt, TakeBuoy (BotProps) and TakeBonus (BotBonuses). Its target is a seat
//! it perceives and can reach (BotTargeting). Whatever the intent, every tick, a tier that
//! dodges_cargo steps out of a sliding crate's path (SH10); then it keeps edge_margin_m from
//! water and open edges, and shoves whoever a shove from where it looks would land on, charging
//! a bracing one on its read. While the ship is level and the match young it spars (BotPacing).
//! It presses only once its view shows its last press. A bot that has stood still for two
//! thinks while walking, with nobody at hand moving to be holding it back, steps aside — or
//! goes round (BotHeadway, BotFloorWay). Its stream also rolls, mistake_rate times a second, a
//! lapse: mistake_seconds walking a heading of its choosing.
//!
//! Ported from the C# `Ai/BotBrain.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_bonuses::BotBonuses;
use crate::ai::bot_floor_way::BotFloorWay;
use crate::ai::bot_floors::BotFloors;
use crate::ai::bot_footing::BotFooting;
use crate::ai::bot_headway::BotHeadway;
use crate::ai::bot_pacing::BotPacing;
use crate::ai::bot_profile::BotProfile;
use crate::ai::bot_props::BotProps;
use crate::ai::bot_reckoning::BotReckoning;
use crate::ai::bot_refuge::BotRefuge;
use crate::ai::bot_search::BotSearch;
use crate::ai::bot_stair::BotStair;
use crate::ai::bot_swim::BotSwim;
use crate::ai::bot_targeting::BotTargeting;
use crate::ai::bot_view::BotView;
use crate::ai::cargo_dodge::CargoDodge;
use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::input_frame::InputFrame;
use crate::match_rules;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::sim_rng::SimRng;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// C# `BotBrain.Intent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Intent {
    #[default]
    SeekHigh = 0,
    LineUp = 1,
    Hunt = 2,
    Guard = 3,
    Brace = 4,
    Recover = 5,
    Ride = 6,
    ClimbOut = 7,
    Flee = 8,
    SwimOut = 9,
    TakeBuoy = 10,
    TakeBonus = 11,
}

impl Intent {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 12;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Intent> {
        match value {
            0 => Some(Intent::SeekHigh),
            1 => Some(Intent::LineUp),
            2 => Some(Intent::Hunt),
            3 => Some(Intent::Guard),
            4 => Some(Intent::Brace),
            5 => Some(Intent::Recover),
            6 => Some(Intent::Ride),
            7 => Some(Intent::ClimbOut),
            8 => Some(Intent::Flee),
            9 => Some(Intent::SwimOut),
            10 => Some(Intent::TakeBuoy),
            11 => Some(Intent::TakeBonus),
            _ => None,
        }
    }
}

/// What one tick's intent asks for: a walk, a look, buttons, whether open drops may be ignored — the water never is — and whether no shove may be thrown.
#[derive(Clone, Debug)]
pub struct Steer {
    pub move_: Vec2,
    pub watch: Vec2,
    pub buttons: i32,
    pub heedless: bool,
    pub hold_fire: bool,
}

/// A bot is a player (D10): it reads a BotView and answers an InputFrame, nothing more, rolling only its own stream. It plays §7's intents. Every think_period ticks one arbiter picks what it does: the first of the urgent intents whose reason holds, else the best scored of the rest, the one it has kept unless another beats it by its profile's hysteresis. Every tick in between it steers toward that intent's goal and turns its look toward what matters, no faster than its turn rate. Urgent first: SwimOut, in the sea, for the nearest way out it can reach; Flee, its open deck giving way, for its refuge; ClimbOut, its floor within climb_margin_m of the sea or its way to its refuge dipping under, for its refuge (BotRefuge) — wading out when every dry way leads only to floors going under; Ride, a lurch telegraphed or under way; Recover, water or an open edge within its margin on a deck tilted past the grip angle toward it; Brace, a seat facing it that could be winding up a shove that would land, on the read brace_read gives; Guard, a seat in the sea within guard_range_m. Then scored — the hunt and the line-up for more, the more of the ship's decks are under water: SeekHigh, LineUp, Hunt, TakeBuoy (BotProps) and TakeBonus (BotBonuses). Its target is a seat it perceives and can reach (BotTargeting). Whatever the intent, every tick, a tier that dodges_cargo steps out of a sliding crate's path (SH10); then it keeps edge_margin_m from water and open edges, and shoves whoever a shove from where it looks would land on, charging a bracing one on its read. While the ship is level and the match young it spars (BotPacing). It presses only once its view shows its last press. A bot that has stood still for two thinks while walking, with nobody at hand moving to be holding it back, steps aside — or goes round (BotHeadway, BotFloorWay). Its stream also rolls, mistake_rate times a second, a lapse: mistake_seconds walking a heading of its choosing.
pub struct BotBrain {
    pub seat: i32,
    /// What the bot does, as its last think chose it.
    pub does: Intent,
    /// The seat it goes at, or -1 for none.
    pub target: i32,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    /// Its way out of a sliding crate's path (SH10).
    dodge: CargoDodge,
    /// Its props, and the lifebuoy it goes for as the last think scored it (#273).
    props: BotProps,
    buoy_score: f64,
    /// The bonuses aboard and its own, and its score as the last think chose it (#307).
    bonuses: BotBonuses,
    bonus_score: f64,
    /// The floors of the frame it stands in (BotFloors, SH32), and that frame's.
    floors: Shared<BotFloors>,
    up: i32,
    surfaces: Shared<Surfaces>,
    walk_graph: Shared<WalkGraph>,
    footing: Shared<BotFooting>,
    stair: BotStair,
    floor_way: BotFloorWay,
    /// Whom it goes at, and the drop behind its target.
    targeting: BotTargeting,
    rng: SimRng,
    /// What the match is played for (MatchRules.MatchGoal): its targeting fights by it.
    plays_for: match_rules::MatchGoal,
    /// The zone its intent makes for, or WalkGraph.None.
    goal: i32,
    /// The portals to it, as the last think found them; steered along until the next.
    legs: Vec<walk_graph::Portal>,
    /// Whether it climbs because its floor was about to flood: on until it stands in its goal.
    climbing: bool,
    /// Whether its way to where it climbs is a wade (BotRefuge.WadeOut), heedless of water.
    wading: bool,
    /// The refuge it chose at the last think, or WalkGraph.None, and what chooses it.
    refuge: i32,
    refuges: BotRefuge,
    /// Where it looks for the last seats when it sees none of them (#737).
    search: BotSearch,
    aim_offset: f64,
    think_in: i32,
    last_buttons: i32,
    /// The look this brain last sent, or -1 before its first: it turns from there no faster than its profile's turn rate (D10).
    look: i32,
    /// Whether this think's reads came up: brace against a windup, charge a brace.
    reads_brace: bool,
    reads_charge: bool,
    /// Ticks this charge has been held for; 0 when not charging.
    charge_held: i32,
    charge_full_ticks: i32,
    /// The tick of its last shove press, -1 for none.
    pressed_at: i32,
    /// A lapse under way: ticks of it left, the heading it walks, and whether it is heedless of open drops.
    lapse: i32,
    lapse_heading: Vec2,
    lapse_heedless: bool,
    /// Where it stood at the last think, whether it meant to walk since, and how many thinks running it has meant to and not moved.
    stood_at: Vec3,
    walking: bool,
    stuck: i32,
    /// The tick it set off walking on, this time.
    walked_from: i32,
    /// Where it saw every seat at the last think, by seat.
    others_at: IndexMap<i32, Vec3>,
    /// Whether its walking gets it anywhere: jiggling against a wall is no headway.
    headway: BotHeadway,
    /// Whether, at the last think, water or an open edge stood within the edge margin plus the walk to the next think: until then, nothing nearer needs looking for.
    edges_near: bool,
    /// In the sea, where it swims for.
    swim: BotSwim,
    /// Where it stands now, its view being reaction_ticks old.
    reckoning: BotReckoning,
    /// Where it keeps off the edges from this tick: reckoned by its walks, and past the grip angle by its seen velocity too — the same place on a deck that grips.
    edge_from: Vec3,
    edge_also: Vec3,
    /// The tick of its view, from which it steps its walks since nearing a stair (FollowRoute); -1 while it is seen held at its start, where no walk has moved it.
    seen_tick: i32,
    /// How hard it fights, as the last think found the match: how much it presses, its spar margin.
    pacing: BotPacing,
    /// How far ahead of its target it aims, as the last think found it: the share of where the target's seen velocity carries it over the bot's reaction time.
    lead: f64,
    /// How many times it has searched the walk graph afresh, off the route it had.
    replans: i32,
    /// Its think's search of the walk graph, searched into again at the next: nothing it is handed to keeps it past the think.
    found: WalkSearch,
}

impl BotBrain {
    /// How many intents there are.
    const INTENTS: i32 = 12;

    /// rng is this seat's own stream, SeedStreams' (match seed, seat); bonusRules the match's (MatchConfig.BonusRules), null for a match without bonuses.
    /// C# defaults: playsFor = MatchRules.MatchGoal.LastStanding, bonusRules = null.
    pub fn new(
        bot_seat: i32,
        profile: Arc<BotProfile>,
        rules: Arc<BrawlRules>,
        layout: Arc<ShipLayout>,
        floors: Shared<BotFloors>,
        rng: SimRng,
        plays_for: match_rules::MatchGoal,
        bonus_rules: Option<Arc<BonusRules>>,
    ) -> Self {
        todo!()
    }

    /// How many times it has searched the walk graph afresh because it strayed off the route it had — every one a full search; only counted, never read by its play.
    pub fn replans(&self) -> i32 {
        todo!()
    }

    pub fn decide(&mut self, view: &mut BotView, tick: i32) -> InputFrame {
        todo!()
    }
}
