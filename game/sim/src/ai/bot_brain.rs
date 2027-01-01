//! A bot is a player: it reads a BotView and answers an InputFrame, rolling only its own stream.

use crate::ai::bot_bonuses::BotBonuses;
use crate::ai::bot_chase::BotChase;
use crate::ai::bot_floor_way::BotFloorWay;
use crate::ai::bot_floors::BotFloors;
use crate::ai::bot_footing::{BotFooting, Margin};
use crate::ai::bot_headway::BotHeadway;
use crate::ai::bot_lifts::BotLifts;
use crate::ai::bot_pacing::BotPacing;
use crate::ai::bot_profile::BotProfile;
use crate::ai::bot_props::BotProps;
use crate::ai::bot_reckoning::BotReckoning;
use crate::ai::bot_refuge::BotRefuge;
use crate::ai::bot_roam::BotRoam;
use crate::ai::bot_stair::BotStair;
use crate::ai::bot_swim::BotSwim;
use crate::ai::bot_targeting::{BotTargeting, Stakes};
use crate::ai::bot_throws::{BotThrows, Throw};
use crate::ai::bot_unstick::{BotUnstick, Try};
use crate::ai::bot_view::BotView;
use crate::ai::cargo_dodge::CargoDodge;
use crate::ai::snap;
use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::faces::{Faces, Up};
use crate::hang_holds::HangHolds;
use crate::input_frame::InputFrame;
use crate::match_state::MatchPhase;
use crate::player_state::{PlayerAction, PlayerBody};
use crate::prop_state::PropBody;
use crate::seat_rules::SeatRules;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::shove_resolver::{Attempt, Candidate, ShoveResolver};
use crate::sim_math::SimMath;
use crate::sim_rng::SimRng;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::flat;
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
    /// Ours (ADR 0596): from here on none is the reference's.
    Roam = 12,
}

impl Intent {
    /// C#'s `...Count` beside an enum.
    pub const COUNT: i32 = 13;

    /// As C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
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
            12 => Some(Intent::Roam),
            _ => None,
        }
    }
}

/// `heedless` ignores open drops, never the water.
#[derive(Clone, Debug)]
struct Steer {
    pub move_: Vec2,
    pub watch: Vec2,
    pub buttons: i32,
    pub heedless: bool,
    pub wades: bool,
    pub hold_fire: bool,
}

/// The seat it last shoved, where that stood, and the shoves it has stood there through.
struct Pinned {
    seat: i32,
    at: Vec3,
    shoves: i32,
    let_be_until: i32,
}

impl Default for Pinned {
    fn default() -> Self {
        Pinned {
            seat: -1,
            at: Vec3::INF,
            shoves: 0,
            let_be_until: -1,
        }
    }
}

/// Where it last got a body's radius on as it walked away from something, and which way.
struct GivesWay {
    from: Vec3,
    way: Vec2,
    since: i32,
    asked: i32,
}

impl GivesWay {
    /// Seconds a body's radius from nowhere before it stands: a crate's pin is left sooner.
    const HELD_S: f64 = 1.0;

    /// Seconds unasked before it tries the same way again: a line that comes and goes is one line.
    const AFRESH_S: f64 = 4.0;

    /// Body's radii a lean to and fro takes a body, and gets it nowhere.
    const SWAY: f64 = 3.0;

    /// Cosine of the turn past which it is another way, to be tried afresh.
    const SAME_WAY: f64 = 0.5;

    fn done() -> Self {
        GivesWay {
            from: Vec3::INF,
            way: Vec2::ZERO,
            since: 0,
            asked: 0,
        }
    }

    fn walks(&self) -> bool {
        self.from != Vec3::INF
    }

    /// Sent back within a stride and seconds of the way it was sent: between two things, it stands.
    fn between(&mut self, at: Vec3, way: Vec2, radius: f64, tick: i32) -> bool {
        let back = self.way.dot(way) < 0.0
            && flat(at, self.from) < radius
            && tick - self.asked < Ticks::from_seconds(Self::AFRESH_S);
        if back {
            self.asked = tick;
        }

        back
    }

    /// Held by a wall or a rail it is as far off as it gets that way: it stands.
    fn held(&mut self, at: Vec3, way: Vec2, radius: f64, tick: i32) -> bool {
        let gone = flat(at, self.from) >= radius
            || tick - self.asked >= Ticks::from_seconds(Self::AFRESH_S);
        self.asked = tick;
        if gone || self.way.dot(way.normalized()) < Self::SAME_WAY {
            self.from = at;
            self.way = way.normalized();
            self.since = tick;
        }

        tick - self.since >= Ticks::from_seconds(Self::HELD_S)
    }

    /// Leaned one way and another for a second and still at the one place: it stands.
    fn sways(&mut self, at: Vec3, way: Vec2, radius: f64, tick: i32) -> bool {
        let gone = flat(at, self.from) >= radius * Self::SWAY
            || tick - self.asked >= Ticks::from_seconds(Self::AFRESH_S);
        if gone {
            self.from = at;
            self.since = tick;
        }

        self.way = way.normalized();
        self.asked = tick;
        tick - self.since >= Ticks::from_seconds(Self::HELD_S)
    }
}

/// Each think: the first urgent intent whose reason holds, else the best scored, with hysteresis.
pub struct BotBrain {
    pub seat: i32,
    pub does: Intent,
    /// -1 for none.
    pub target: i32,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    dodge: CargoDodge,
    props: BotProps,
    buoy_score: f64,
    bonuses: BotBonuses,
    bonus_score: f64,
    roam: BotRoam,
    roam_score: f64,
    /// The ground it last chose to stand on, kept till another is clearly better.
    perch: i32,
    floors: Shared<BotFloors>,
    up: i32,
    surfaces: Shared<Surfaces>,
    walk_graph: Shared<WalkGraph>,
    footing: Shared<BotFooting>,
    stair: BotStair,
    floor_way: BotFloorWay,
    targeting: BotTargeting,
    throws: BotThrows,
    /// The seat whose shove last sent it into the sea, -1 for none: it spars with that one no more.
    feud: i32,
    rng: SimRng,
    goal: i32,
    legs: Vec<walk_graph::Portal>,
    /// Its floor was about to flood: on until it stands in its goal.
    climbing: bool,
    /// Its way up is a wade (BotRefuge.WadeOut), heedless of water.
    wading: bool,
    refuge: i32,
    refuges: BotRefuge,
    aim_offset: f64,
    think_in: i32,
    last_buttons: i32,
    /// -1 before its first; it turns from there no faster than its turn rate.
    look: i32,
    reads_brace: bool,
    reads_charge: bool,
    /// 0…1, rolled each think: a knob over it is a thing this think sees.
    wits: f64,
    /// The way a shove in its windup is to send a body, kept to till it goes.
    sends_way: Vec2,
    /// Its way out of a pinch, held for the ticks left of it, and how many since it got anywhere.
    wriggle: Vec2,
    wriggle_left: i32,
    wriggled: i32,
    /// Where, standing, it last pushed off an edge and got nowhere.
    pinned_at: Vec3,
    /// Ticks braced on end at a seat that throws nothing, and those left of its rest from it.
    braced: i32,
    brace_rest: i32,
    /// Its step off a seat's line, seen through for the ticks left of it.
    aside: Vec2,
    aside_left: i32,
    /// The last way it walked, and when it last turned back on one.
    went: Vec2,
    turned_at: i32,
    charge_held: i32,
    /// Its charge is kept past full till this tick for somebody to come in reach (`lies_in_wait`).
    waits_until: i32,
    waits_for: i32,
    charge_full_ticks: i32,
    /// -1 for none.
    pressed_at: i32,
    /// Its last Grab press at a hold (ADR 0106), -1 for none; a let-go then holds Grab to scramble.
    handed_at: i32,
    let_go: bool,
    /// Hand over hand along a level hold for room to pull up (ADR 0106): 1 or -1, turned at its end.
    along_way: f64,
    /// Since when it hangs off her, and the tick before the last: -1 for not.
    hung_since: i32,
    hung_at: i32,
    /// When it last let go of a hold off her, -1 for never: it catches none for a while.
    dropped_at: i32,
    /// When a spar's shove leaves its windup, -1 for none: its look is held till then.
    aims_until: i32,
    windup_ticks: i32,
    /// The last tick it holds Brace for a Brace kick (ADR 0111), -1 for none.
    kick_until: i32,
    active_ticks: i32,
    /// Ticks of a lapse left.
    lapse: i32,
    lapse_heading: Vec2,
    lapse_heedless: bool,
    /// At the last think; `stuck` counts thinks running it meant to walk and did not move.
    stood_at: Vec3,
    walking: bool,
    stuck: i32,
    /// From her low side as she lurches, from the others on its perch, and from an edge it stood by.
    rides: GivesWay,
    keeps_off: GivesWay,
    off_edges: GivesWay,
    /// From what a seat about could shove it over as it stands, and off that seat's line.
    bends: GivesWay,
    asides: GivesWay,
    /// Where it last got a body's radius on, its ticks walked since; a jump's ticks left and way.
    mount_from: Vec3,
    mount_walked: i32,
    prop_reach: Vec<f64>,
    mount_left: i32,
    mount_way: Vec2,
    unstick: BotUnstick,
    /// The doors and stairs it could not get to, let be a while.
    shut: BotChase,
    /// To the prop it is to shove out of its way, zero for none, and the ticks it has for it.
    moves: Vec2,
    moves_left: i32,
    pinned: Pinned,
    /// The last push off an edge while it stood, where the first of its run was, and when it was.
    pushed: Vec2,
    pushed_from: Vec3,
    pushed_at: i32,
    /// Until it is held off the way it wades, in this swim.
    wades_on: bool,
    /// It swam when last seen, and climbed nothing.
    afloat: bool,
    walked_from: i32,
    others_at: IndexMap<i32, Vec3>,
    /// Jiggling against a wall is no headway.
    headway: BotHeadway,
    /// An edge within the margin plus the walk to the next think: else none needs looking for.
    edges_near: bool,
    swim: BotSwim,
    /// Where it stands now, its view being reaction_ticks old.
    reckoning: BotReckoning,
    /// Reckoned by its walks, and past the grip angle by its seen velocity too.
    edge_from: Vec3,
    edge_also: Vec3,
    /// Its walks near a stair are stepped from here (FollowRoute); -1 while held at its start.
    seen_tick: i32,
    pacing: BotPacing,
    /// A share of the target's seen travel over the bot's reaction time.
    lead: f64,
    replans: i32,
    /// Reused by each think; nothing keeps it past the think.
    found: WalkSearch,
}

#[derive(Clone, Copy)]
struct Sight<'a> {
    seen: &'a Snapshot,
    me: &'a Snapshot,
    mark: Option<&'a Snapshot>,
    now_pos: Vec3,
    pose: &'a Arc<ShipPose>,
}

struct Ground {
    found: WalkSearch,
    under: f64,
    highest: i32,
    refuge: i32,
    my_zone: i32,
    feet: f64,
    floor_height: f64,
    wade: Vec<walk_graph::Portal>,
}

struct FloorParts {
    surfaces: Shared<Surfaces>,
    footing: Shared<BotFooting>,
    stair: BotStair,
    floor_way: BotFloorWay,
    targeting: BotTargeting,
    throws: BotThrows,
    swim: BotSwim,
    refuges: BotRefuge,
}

impl FloorParts {
    fn new(
        seat: i32,
        up: i32,
        profile: &Arc<BotProfile>,
        rules: &Arc<BrawlRules>,
        graph: &Shared<WalkGraph>,
    ) -> Self {
        let surfaces = graph.borrow().surfaces();
        let lag = (profile.reaction_ticks + profile.think_period) as f64 * Ticks::SECONDS_PER_TICK;
        let footing = Shared::new(BotFooting::new(
            surfaces.clone(),
            graph.clone(),
            Arc::clone(rules),
            profile.edge_margin_m,
            lag,
        ));
        FloorParts {
            stair: BotStair::new(graph.clone(), Arc::clone(rules), Arc::clone(profile)),
            floor_way: BotFloorWay::new(graph.clone(), Arc::clone(rules), profile.think_period),
            targeting: BotTargeting::new(
                seat,
                up / Faces::UP_COUNT,
                Arc::clone(profile),
                Arc::clone(rules),
                footing.clone(),
                graph.clone(),
            ),
            throws: BotThrows::new(
                seat,
                up / Faces::UP_COUNT,
                Arc::clone(rules),
                footing.clone(),
                surfaces.clone(),
            ),
            swim: BotSwim::new(graph.clone(), Arc::clone(rules), Arc::clone(profile)),
            refuges: BotRefuge::new(graph.clone(), Arc::clone(profile)),
            surfaces,
            footing,
        }
    }
}

/// Its body at `at`, the shove reaching `up` metres higher over its thrower's feet (Undertow).
fn lands_up(
    rules: &BrawlRules,
    surfaces: &Shared<Surfaces>,
    look: i32,
    from: Vec3,
    (entry, at): (Option<&Snapshot>, Option<Vec3>),
    up: f64,
) -> bool {
    let (Some(entry), Some(pos)) = (entry, at) else {
        return false;
    };
    if snap::flag(entry, "out") || entry.contains_key(BotView::REMEMBERED) {
        return false;
    }

    let surfaces = surfaces.borrow();
    let candidate = Candidate::new(
        snap::int(entry, "seat"),
        pos,
        rules.body_radius,
        rules.height_at(&surfaces, pos),
    );
    // Whose shove it is Lands never asks: none's.
    let attempt = Attempt::new(
        -1,
        from,
        rules.body_radius,
        Vec2::from_angle(InputFrame::yaw_angle(look)),
    )
    .reaching_up(up);
    ShoveResolver::lands(
        &attempt,
        &candidate,
        rules.shove_reach,
        rules.shove_cone_deg,
        &surfaces,
        rules.step_height,
    )
}

impl Steer {
    fn watch_seat(&mut self, mark: &Snapshot, from: Vec3) {
        let at = snap::vec3(mark, "pos");
        self.watch = Vec2::new(at.x - from.x, at.z - from.z);
    }

    /// It moves instead.
    fn unbrace(&mut self) {
        if self.buttons == InputFrame::BRACE {
            self.buttons = 0;
            self.hold_fire = false;
        }
    }

    fn new() -> Self {
        Steer {
            move_: Vec2::ZERO,
            watch: Vec2::ZERO,
            buttons: 0,
            heedless: false,
            wades: false,
            hold_fire: false,
        }
    }
}

impl BotBrain {
    /// For a trace: its goal's zone, whether it climbs or wades, and its next leg's entry and zone.
    #[doc(hidden)]
    pub fn routed(&self) -> (i32, bool, bool, Option<(Vec3, i32)>) {
        let leg = self.legs.first().map(|leg| (leg.entry, leg.to_zone));
        (self.goal, self.climbing, self.wading, leg)
    }

    const SCORED: [Intent; 6] = [
        Intent::SeekHigh,
        Intent::LineUp,
        Intent::Hunt,
        Intent::TakeBuoy,
        Intent::TakeBonus,
        Intent::Roam,
    ];

    const NO_KEEP: [i32; 0] = [];

    /// A perch's m² a bot spars on: less, and every shove there would send somebody off it.
    const SPAR_ROOM: f64 = 4.0;

    /// Metres over the water of the lowest ground a temper stands on of its own accord.
    const PERCH_CLEAR: f64 = 1.2;

    /// rng is the seat's own SeedStreams stream; bonus rules None without bonuses (C#: null).
    pub fn new(
        bot_seat: i32,
        profile: Arc<BotProfile>,
        rules: Arc<BrawlRules>,
        layout: Arc<ShipLayout>,
        floors: Shared<BotFloors>,
        rng: SimRng,
        bonus_rules: Option<Arc<BonusRules>>,
    ) -> Self {
        let dodge = CargoDodge::new(
            Arc::clone(&profile),
            Arc::clone(&rules),
            layout.props.clone(),
        );
        let props = BotProps::new(
            bot_seat,
            Arc::clone(&profile),
            Arc::clone(&rules),
            Arc::clone(&layout),
            bonus_rules.clone(),
        );
        let bonuses = BotBonuses::new(
            bot_seat,
            Arc::clone(&profile),
            Arc::clone(&rules),
            Arc::clone(&layout),
            bonus_rules,
        );
        let mut reckoning = BotReckoning::new(Arc::clone(&profile), Arc::clone(&rules));
        let headway = BotHeadway::new(Arc::clone(&rules));

        // StandOn(Faces.Up.Deck): the brain's first floors.
        let up = Up::Deck as i32;
        let walk_graph = floors.borrow_mut().graph(up, None);
        let parts = FloorParts::new(bot_seat, up, &profile, &rules, &walk_graph);
        reckoning.stand_on(parts.footing.clone(), parts.surfaces.clone());
        let roam = BotRoam::new(
            bot_seat,
            walk_graph.clone(),
            Arc::clone(&profile),
            Arc::clone(&rules),
            &rng,
        );
        let unstick = BotUnstick::new(Arc::clone(&rules));
        let pacing = BotPacing::new(Arc::clone(&profile), parts.targeting.carry);
        let charge_full_ticks = Ticks::from_seconds(rules.charge_full);
        let windup_ticks = Ticks::from_seconds(rules.shove_windup);
        let active_ticks = Ticks::from_seconds(rules.shove_active);
        BotBrain {
            seat: bot_seat,
            does: Intent::SeekHigh,
            target: -1,
            profile,
            rules,
            dodge,
            props,
            buoy_score: 0.0,
            bonuses,
            bonus_score: 0.0,
            roam,
            roam_score: 0.0,
            perch: WalkGraph::NONE,
            floors,
            up,
            surfaces: parts.surfaces,
            walk_graph,
            footing: parts.footing,
            stair: parts.stair,
            floor_way: parts.floor_way,
            targeting: parts.targeting,
            throws: parts.throws,
            feud: -1,
            rng,
            goal: WalkGraph::NONE,
            legs: Vec::new(),
            climbing: false,
            wading: false,
            refuge: WalkGraph::NONE,
            refuges: parts.refuges,
            aim_offset: 0.0,
            think_in: 0,
            last_buttons: 0,
            look: -1,
            reads_brace: false,
            reads_charge: false,
            wits: 1.0,
            sends_way: Vec2::ZERO,
            wriggle: Vec2::ZERO,
            pinned_at: Vec3::INF,
            wriggle_left: 0,
            wriggled: 0,
            braced: 0,
            brace_rest: 0,
            aside: Vec2::ZERO,
            aside_left: 0,
            went: Vec2::ZERO,
            turned_at: i32::MIN / 2,
            charge_held: 0,
            waits_until: -1,
            waits_for: -1,
            charge_full_ticks,
            pressed_at: -1,
            handed_at: -1,
            let_go: false,
            along_way: 1.0,
            hung_since: -1,
            hung_at: -1,
            dropped_at: -1,
            aims_until: -1,
            windup_ticks,
            kick_until: -1,
            active_ticks,
            lapse: 0,
            lapse_heading: Vec2::ZERO,
            lapse_heedless: false,
            stood_at: Vec3::INF,
            walking: false,
            stuck: 0,
            rides: GivesWay::done(),
            keeps_off: GivesWay::done(),
            off_edges: GivesWay::done(),
            bends: GivesWay::done(),
            asides: GivesWay::done(),
            mount_from: Vec3::INF,
            prop_reach: layout
                .props
                .iter()
                .map(|prop| SimMath::max(prop.radius, SimMath::max(prop.half.x, prop.half.y)))
                .collect(),
            mount_walked: 0,
            mount_left: 0,
            mount_way: Vec2::ZERO,
            unstick,
            shut: BotChase::default(),
            moves: Vec2::ZERO,
            moves_left: 0,
            pinned: Pinned::default(),
            pushed: Vec2::ZERO,
            pushed_from: Vec3::INF,
            pushed_at: -1_000,
            wades_on: true,
            afloat: false,
            walked_from: 0,
            others_at: IndexMap::new(),
            headway,
            edges_near: true,
            swim: parts.swim,
            reckoning,
            edge_from: Vec3::ZERO,
            edge_also: Vec3::ZERO,
            seen_tick: 0,
            pacing,
            lead: 0.0,
            replans: 0,
            found: WalkSearch::default(),
        }
    }

    /// Full searches after straying off its route; counted, never read by its play.
    pub fn replans(&self) -> i32 {
        self.replans
    }

    /// A think weighs most, then a floor look, then a step; read, never acted on.
    pub fn weight(&self) -> u32 {
        let thinks = if self.think_in <= 0 { 2 } else { 0 };
        let looks = u32::from(self.floor_way.looks_next());
        thinks + looks
    }

    /// For the tests (C#'s reflection on `_props`).
    #[doc(hidden)]
    pub fn props(&self) -> &BotProps {
        &self.props
    }

    pub fn decide(&mut self, view: &mut BotView, tick: i32) -> InputFrame {
        // Out, it has nothing left to decide: it does not look at the others either.
        if view.is_empty() || view.out() {
            return InputFrame::new(self.seat, tick, Vec2i::ZERO, 0, 0);
        }

        let seen = view.snapshot();
        let Some(me) = view.entry(self.seat) else {
            return InputFrame::new(self.seat, tick, Vec2i::ZERO, 0, 0);
        };

        let first = self.look == -1;
        if first {
            self.look = InputFrame::quantize_yaw(snap::double(&me, "facing"));
        }

        let pose = view.pose();
        let now_pos = self.stand(view.up(), &seen, &me, &pose);
        if snap::int(&me, "state") == PlayerBody::Swimming as i32 {
            if self.does != Intent::SwimOut && self.profile.grudge_weight > 0.0 {
                self.feud = self.sent_in_by(&seen, &me);
            }

            self.does = Intent::SwimOut;
            self.afloat = snap::int(&me, "climb") == 0;
            return self.swim_out(&seen, &me, now_pos, &pose, tick);
        }

        // Down a hold or a stairwell still dry, by no climb: it would swim at the same again.
        if std::mem::take(&mut self.afloat) && pose.above_water_held(now_pos) > 0.0 {
            self.swam_in_vain(tick);
        }

        if snap::int(&me, "hang") != 0 {
            return self.hang_on(&seen, &me, now_pos, &pose, tick);
        }

        let mut mark = view.entry(self.target);
        if self.does == Intent::SwimOut {
            // Out of the sea: a fresh look round on deck.
            self.think_in = 0;
            self.wades_on = true;
        } else if let Some(seen_mark) = &mark {
            if seen_mark.contains_key(BotView::REMEMBERED)
                && flat(now_pos, snap::vec3(seen_mark, "pos")) < self.rules.body_radius * 4.0
            {
                // Where it last saw its target, and nobody there: time to think again.
                self.think_in = 0;
            }
        }

        if self.think_in <= 0 {
            self.think(view, &me, now_pos, &pose);

            // After the first, each seat thinks on its own beat: never every bot at once.
            self.think_in = self.profile.think_period
                - if first {
                    self.seat % self.profile.think_period
                } else {
                    0
                };
            mark = view.entry(self.target);
        }

        self.think_in -= 1;
        self.brace_rest = SimMath::max_i32(self.brace_rest - 1, 0);
        let mark = mark.as_deref();
        let mut steer = self.steer(&seen, &me, mark, now_pos, &pose);
        self.settle(&mut steer, tick);
        let sight = Sight {
            seen: &seen,
            me: &me,
            mark,
            now_pos,
            pose: &pose,
        };
        let buttons = self.buttons(&sight, &steer, tick);
        if steer.move_ != Vec2::ZERO && !self.walking {
            self.walked_from = tick;
        }

        self.walking = steer.move_ != Vec2::ZERO;
        self.last_buttons = buttons;
        // A shove goes where its thrower looks as its windup ends: sparring, the look it checked.
        if tick > self.aims_until {
            let facing = self.waits_facing(&seen, now_pos, tick);
            self.turn_toward(facing.unwrap_or(if steer.watch != Vec2::ZERO {
                steer.watch
            } else {
                steer.move_
            }));
        } else {
            self.turn_toward(self.sends_way);
        }

        let frame = InputFrame::new(
            self.seat,
            tick,
            InputFrame::quantize(steer.move_),
            buttons,
            self.look,
        );
        self.reckoning.sent(frame);
        frame
    }

    fn stand(&mut self, up: i32, seen: &Snapshot, me: &Snapshot, pose: &Arc<ShipPose>) -> Vec3 {
        self.stand_on(up, Some(pose));
        let seat_rules = self.props.rules(seen);
        self.footing.borrow_mut().seat_rules = seat_rules;

        // As a player sees them, for the footing's probes too: broken railings, crates.
        self.floors.borrow_mut().honour(self.up, pose, seen);

        // Edges kept from its walks, which a turn cannot hide; past the grip angle from both.
        let seen_tick = snap::int(seen, "tick");
        let now_pos = self.reckoning.reckon(me);
        self.footing
            .borrow_mut()
            .stand(now_pos, snap::int(me, "surface"), pose);
        let slides = self.footing.borrow().slides(pose);
        self.edge_from = self.reckoning.by_walks(me, seen_tick, now_pos);
        self.edge_also = if slides { now_pos } else { self.edge_from };
        self.seen_tick = if snap::int(seen, "phase") == MatchPhase::Countdown as i32 {
            -1
        } else {
            seen_tick
        };
        now_pos
    }

    fn steer(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> Steer {
        let mut steer = self.steer_for(seen, me, mark, now_pos, pose);
        if self.lapse > 0 {
            self.lapse -= 1;
            steer.move_ = self.lapse_heading;
            steer.watch = Vec2::ZERO;
            steer.buttons = 0;
            steer.hold_fire = false;
            steer.heedless = self.lapse_heedless;
        } else if self.rests_first(&steer, me, now_pos, pose) {
            steer.move_ = Vec2::ZERO;
        }

        if self.leaves_a_lift(&mut steer, me, mark, now_pos, pose)
            || self.mounts(&mut steer, seen, me, now_pos, pose)
            || self.unsticks(&mut steer, seen, me, now_pos, pose)
        {
            return steer;
        }

        self.wriggles(&mut steer);

        // Stuck, it dodges none: a crate the slope pins on it stays, dodging held it (ADR 0059).
        if !steer.heedless && self.stuck < 2 && self.wriggle_left == 0 {
            self.out_of_cargo(&mut steer, seen, now_pos, pose);
        }

        if self.brace_rest > 0 && self.lapse == 0 && !steer.heedless {
            self.backs_off(&mut steer, seen, me, now_pos);
        } else {
            self.minds_its_line(&mut steer, seen, me, now_pos, pose);
        }

        if steer.watch == Vec2::ZERO && self.lapse == 0 {
            steer.watch = self.targeting.nearest_way(seen, now_pos);
        }

        // On a hatch or a crate, its edge is no drop to keep off: it steps down where its way goes.
        let surface = snap::int(me, "surface");
        if self.rules.mount_control > self.rules.air_control
            && surface != Surfaces::NONE
            && self.surfaces.borrow().footing(surface) != surface
        {
            steer.heedless = true;
        }

        self.footing.borrow_mut().heed_water = !(self.wading || steer.wades) || self.lapse > 0;
        let edge_from = self.edge_from;
        let own = steer.move_;
        self.keep_off_edges(&mut steer, me, mark, edge_from, pose);
        let since = self.seen_tick - self.pushed_at;
        let just = since <= Ticks::from_seconds(Self::PUSHED_S);
        if own == Vec2::ZERO && steer.move_ != Vec2::ZERO {
            // Off one side, then off the other: there is no room for its margin, so it stands.
            if steer.move_.dot(self.pushed) < 0.0 {
                self.pinned_at = edge_from;
            }

            if !just {
                self.pushed_from = edge_from;
            }

            self.pushed = steer.move_;
            self.pushed_at = self.seen_tick;
        } else if just && !self.legs.is_empty() && own.dot(self.pushed) < 0.0 {
            // Off its goal, and its route leads back there: no room for its margin there either.
            self.pinned_at = self.pushed_from;
        }

        steer
    }

    /// Seconds after an edge's push in which a way back against it is its goal's, too narrow.
    const PUSHED_S: f64 = 1.0;

    /// Not while its target is in the car with it: there it fights.
    fn leaves_a_lift(
        &self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        let surfaces = self.surfaces.borrow();
        let on = snap::int(me, "surface");
        let Some(way) = BotLifts::way_out(&surfaces, pose, on, now_pos) else {
            return false;
        };
        if mark.is_some_and(|mark| snap::surface_on(mark, self.piece()) == on) {
            return false;
        }

        steer.move_ = way;
        true
    }

    /// Of its way, tried in turn when it does not move: to either side, back, then its own again.
    const WRIGGLES: [f64; 4] = [0.5, -0.5, 1.0, 0.0];

    /// Ticks a wriggle is held, and more each time over, whatever its think period.
    const WRIGGLE_TICKS: i32 = 8;
    const WRIGGLE_MORE: i32 = 4;

    fn wriggles(&mut self, steer: &mut Steer) {
        if self.wriggle_left > 0 {
            self.wriggle_left -= 1;
        } else if self.stuck * self.profile.think_period >= Self::WRIGGLE_TICKS
            && steer.move_ != Vec2::ZERO
            && (self.does != Intent::Ride || !self.rides.walks())
        {
            let turn = Self::WRIGGLES[self.wriggled as usize % Self::WRIGGLES.len()];
            let more = SimMath::min_i32(self.wriggled, 6) * Self::WRIGGLE_MORE;
            self.wriggle = steer.move_.rotated(SimMath::PI * turn);
            self.wriggle_left = Self::WRIGGLE_TICKS + more;
            self.wriggled += 1;
        } else {
            return;
        }

        steer.move_ = self.wriggle;
    }

    /// Ticks a step off a line is seen through, and least between two turns back.
    const ASIDE_TICKS: i32 = 8;
    const TURN_REST: i32 = 7;

    /// Of a stick's throw, under which no thumb holds one: it is at rest.
    const RESTS: f64 = 0.05;

    /// No hand flips a stick back and forth a tick: too soon to turn back again, it stands.
    fn settle(&mut self, steer: &mut Steer, tick: i32) {
        if steer.move_.length() < Self::RESTS {
            steer.move_ = Vec2::ZERO;
        }

        if steer.move_ == Vec2::ZERO || self.wriggle_left > 0 || self.mount_left > 0 {
            return;
        }

        if steer.move_.dot(self.went) < 0.0 {
            if tick - self.turned_at < Self::TURN_REST {
                steer.move_ = Vec2::ZERO;
                return;
            }

            self.turned_at = tick;
        }

        self.went = steer.move_;
    }

    /// In reach of a seat that could put it over an edge, it steps round it; braced, it stands.
    fn minds_its_line(
        &mut self,
        steer: &mut Steer,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        let fights = matches!(
            self.does,
            Intent::Hunt
                | Intent::LineUp
                | Intent::SeekHigh
                | Intent::TakeBonus
                | Intent::Roam
                | Intent::Brace
        );
        if !fights || self.lapse > 0 || steer.heedless || steer.buttons & InputFrame::BRACE != 0 {
            self.aside_left = 0;
            return;
        }

        if self.aside_left > 0 {
            self.aside_left -= 1;
            steer.move_ = self.aside;
            return;
        }

        let (radius, tick) = (self.rules.body_radius, self.seen_tick);
        if self.wits < self.profile.back_read {
            let reach = self.profile.back_reach_m;
            match self.throws.off_the_line(seen, me, now_pos, reach, pose) {
                None => (),
                Some(step) if self.asides.held(now_pos, step, radius, tick) => (),
                Some(step) => {
                    self.aside = step;
                    self.aside_left = Self::ASIDE_TICKS;
                    steer.move_ = step;
                    return;
                }
            }
        }

        // What it takes may lie by an edge, and a spar goes to the rail: it goes there all the same.
        if self.profile.inboard_weight == 0.0
            || self.pacing.spar > 0.0
            || self.does == Intent::TakeBonus
            || !self
                .targeting
                .anyone_within(seen, now_pos, self.profile.inboard_from_m)
        {
            return;
        }

        // Somebody about: its way bends off what it could be shoved over.
        let (quick, charged) = (self.rules.knockback, self.rules.charged_knockback);
        let feared = quick + ((charged - quick) * self.profile.throw_fear);
        let inboard = self.throws.inboard(me, now_pos, feared, pose) * self.profile.inboard_weight;
        // Where it saw itself: its reckoning runs on past each turn.
        let seen_at = snap::vec3(me, "pos");
        let stands = steer.move_ == Vec2::ZERO
            && inboard != Vec2::ZERO
            && (self.bends.between(now_pos, inboard, radius, tick)
                || self.bends.sways(seen_at, inboard, radius, tick));
        if inboard == Vec2::ZERO || stands {
            return;
        }

        let bent = (steer.move_ + inboard).limit_length(1.0);
        steer.move_ = self.footing.borrow().clear_heading(
            now_pos,
            bent.normalized(),
            &Self::NO_KEEP,
            &Self::NO_KEEP,
        ) * bent.length();
    }

    /// Seconds walked within a body's radius of one place before a bot jumps at a low thing.
    const MOUNT_AFTER_S: f64 = 3.0;

    /// Ticks its stick holds a jump's way: the air, and a stride on what it landed on.
    const MOUNT_TICKS: i32 = 24;

    const MOUNT_TURNS: [f64; 5] = [0.0, 0.25, -0.25, 0.5, -0.5];

    /// Metres a jump's height is over the top it lands on.
    const MOUNT_SPARE: f64 = 0.05;

    /// Metres between a body and a prop that boxes it in.
    const BOXED_BY: f64 = 0.15;

    /// Boxed in by her cargo beside a thing low enough to land on, it jumps at it (ADR 0301).
    fn mounts(
        &mut self,
        steer: &mut Steer,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        if self.mount_left > 0 {
            self.mount_left -= 1;
        } else {
            let walks =
                steer.move_ != Vec2::ZERO && snap::int(me, "state") == PlayerBody::Grounded as i32;
            // Where it saw itself: its reckoning strays while a thing holds it.
            let seen_at = snap::vec3(me, "pos");
            if flat(seen_at, self.mount_from) >= self.rules.body_radius {
                self.mount_from = seen_at;
                self.mount_walked = 0;
            }

            self.mount_walked += i32::from(walks);
            let ready = walks
                && self.rules.mount_control > self.rules.air_control
                && self.mount_walked >= Ticks::from_seconds(Self::MOUNT_AFTER_S)
                && self.lapse == 0
                && !snap::flag(me, "exhausted")
                && !self.footing.borrow().slides(pose)
                && self.boxed_by_cargo(seen, now_pos);
            if !ready {
                return false;
            }

            let wish = steer.move_.normalized();
            self.mount_walked = 0;
            let Some(way) = Self::MOUNT_TURNS
                .iter()
                .map(|turn| wish.rotated(SimMath::PI * turn))
                .find(|&way| self.low_ahead(now_pos, way))
            else {
                return false;
            };
            self.mount_left = Self::MOUNT_TICKS;
            self.mount_way = way;
        }

        steer.move_ = self.mount_way;
        steer.buttons = 0;
        steer.heedless = true;
        steer.hold_fire = true;
        true
    }

    /// Ticks it turns to a prop in its way before it lets it be.
    const MOVES_TICKS: i32 = 15;

    /// Walking and nowhere for seconds, it tries what a player would (BotUnstick, ADR 0598).
    fn unsticks(
        &mut self,
        steer: &mut Steer,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        let seen_at = snap::vec3(me, "pos");
        let tick = snap::int(seen, "tick");
        let free = snap::int(me, "state") == PlayerBody::Grounded as i32
            && snap::int(me, "action") == PlayerAction::Idle as i32
            && snap::int(me, "stagger") == 0
            && self.lapse == 0
            && self.charge_held == 0;
        let walks = free && steer.move_ != Vec2::ZERO && steer.buttons & InputFrame::BRACE == 0;
        let tries = self.unstick.tries(seen_at, walks);
        let wish = steer.move_.normalized();
        let crowded = self.targeting.anyone_within(seen, now_pos, Self::ALONE_M);
        match tries {
            Some(Try::Shove) if !crowded => {
                self.moves = self.prop_in_way(seen, seen_at, wish);
                self.moves_left = Self::MOVES_TICKS;
            }
            Some(Try::Another) => self.goes_another_way(tick),
            Some(Try::Leap) if !crowded && !snap::flag(me, "exhausted") => {
                let slides = self.footing.borrow().slides(pose);
                let surfaces = self.surfaces.borrow();
                if let Some(way) = self.unstick.leap(&surfaces, seen_at, wish) {
                    if !slides {
                        self.mount_left = Self::MOUNT_TICKS;
                        self.mount_way = way;
                    }
                }
            }
            Some(Try::BackOut) => {
                let aim = self.legs.first().map(|leg| leg.entry);
                let surfaces = self.surfaces.borrow();
                self.unstick.backs_out(&surfaces, seen_at, aim, tick);
            }
            _ => {}
        }

        let mut buttons = 0;
        if self.mount_left > 0 {
            steer.move_ = self.mount_way;
        } else if self.moves_left > 0 && self.moves != Vec2::ZERO {
            self.moves_left -= 1;
            steer.move_ = Vec2::ZERO;
            steer.watch = self.moves;
            let look = Vec2::from_angle(InputFrame::yaw_angle(self.look));
            let aimed = SimMath::abs(look.angle_to(self.moves)) < Self::MOVES_AIM;
            if aimed && self.moves_left > self.windup_ticks {
                // Its look held there till the windup is over, for that is when a shove goes.
                buttons = InputFrame::SHOVE;
                self.moves_left = self.windup_ticks;
            }
        } else if let Some(way) = self.unstick.out(now_pos, tick) {
            steer.move_ = way;
        } else {
            return false;
        }

        steer.buttons = buttons;
        steer.heedless = true;
        steer.hold_fire = true;
        true
    }

    /// Metres round it with nobody in them before it shoves at a prop or jumps out of a slot.
    const ALONE_M: f64 = 1.3;

    /// Radians off a prop its look may be as it shoves it.
    const MOVES_AIM: f64 = 0.2;

    /// The way to the nearest solid prop within a shove's reach, ahead of it or beside its way.
    fn prop_in_way(&self, seen: &Snapshot, from: Vec3, wish: Vec2) -> Vec2 {
        let mut nearest = self.rules.shove_reach + self.rules.body_radius;
        let mut way = Vec2::ZERO;
        let props = snap::records(seen, "props");
        for (entry, reach) in props.iter().zip(&self.prop_reach) {
            let at = snap::vec3(entry, "pos");
            let off = Vec2::new(at.x - from.x, at.z - from.z);
            let far = off.length() - reach;
            if snap::int(entry, "state") == PropBody::Grounded as i32
                && self.props.is_solid(snap::int(entry, "prop"))
                && (at.y - from.y).abs() < self.rules.body_height * 0.5
                && off.normalized().dot(wish) > 0.0
                && far < nearest
            {
                nearest = far;
                way = off.normalized();
            }
        }

        way
    }

    /// The door or stair it cannot get to counts a detour longer a while; so does whom it goes at.
    fn goes_another_way(&mut self, tick: i32) {
        match self.legs.first() {
            Some(leg) => {
                for portal in self.walk_graph.borrow().both_ways(leg) {
                    let until = self.shut.until(portal, tick, &self.profile);
                    self.shut.let_be(portal, until);
                }

                self.legs.clear();
            }
            None if matches!(self.does, Intent::Hunt | Intent::LineUp) && self.target != -1 => {
                self.targeting.lets_be(self.target, tick);
            }
            None => return,
        }

        self.think_in = 0;
    }

    fn boxed_by_cargo(&self, seen: &Snapshot, from: Vec3) -> bool {
        let props = snap::records(seen, "props");
        props.iter().zip(&self.prop_reach).any(|(entry, reach)| {
            let at = snap::vec3(entry, "pos");
            snap::int(entry, "state") == PropBody::Grounded as i32
                && (at.y - from.y).abs() < self.rules.step_height
                && flat(at, from) < self.rules.body_radius + reach + Self::BOXED_BY
        })
    }

    /// A floor a body's width on, over a step up and under a jump's height.
    fn low_ahead(&self, from: Vec3, way: Vec2) -> bool {
        let surfaces = self.surfaces.borrow();
        let step = self.rules.step_height;
        let reach = self.rules.body_radius * 2.0;
        let at = from + Vec3::new(way.x * reach, self.rules.jump_height - step, way.y * reach);
        let top = surfaces.under(at, step, Surfaces::NONE);
        if top == Surfaces::NONE {
            return false;
        }

        let rise = surfaces.height_at(top, at) - from.y;
        rise > step && rise < self.rules.jump_height - Self::MOUNT_SPARE
    }

    fn buttons(&mut self, sight: &Sight<'_>, steer: &Steer, tick: i32) -> i32 {
        let Sight {
            seen,
            me,
            mark,
            now_pos,
            pose,
        } = *sight;
        // Jump goes alone and afresh: the sim takes its press from a body idle.
        if self.mount_left > 0 {
            return if self.mount_left == Self::MOUNT_TICKS {
                InputFrame::JUMP
            } else {
                0
            };
        }

        let mut buttons = steer.buttons;

        // A Grab press goes alone: a shove with it starts a windup, and a windup takes nothing.
        let mut grab = 0;
        if self.does == Intent::TakeBuoy {
            let surfaces = self.surfaces.borrow();
            grab = self
                .props
                .grab(seen, me, now_pos, self.look, &surfaces, tick);
        } else if self.does == Intent::TakeBonus {
            let surfaces = self.surfaces.borrow();
            grab = self
                .bonuses
                .grab(seen, me, now_pos, self.look, &surfaces, tick);
        }

        if grab == 0 && self.catches(seen, me, mark, now_pos, pose, tick) {
            // Sliding or falling at the water or an edge, a hold in reach (ADR 0106).
            return self.hand_press(seen, tick, false);
        }

        if grab != 0 {
            return grab;
        }

        if self.charge_held > 0 {
            buttons = self.hold_charge(seen, me, now_pos, tick);
            if self.mine().kick > 1.0 {
                self.kick_until = tick + self.active_ticks;
            }
        } else if !steer.hold_fire {
            let shove = self.shove(sight, tick);
            if shove != 0 {
                buttons = shove;
                if self.mine().kick > 1.0 {
                    self.kick_until = tick + self.windup_ticks + self.active_ticks;
                }
            }
        }

        if self.scrambles(me, steer, pose, tick) {
            buttons |= InputFrame::GRAB;
        }

        // Holding a Brace kick, Brace held from the press till the shove lands makes it a kick.
        if tick <= self.kick_until {
            buttons |= InputFrame::BRACE;
        }

        buttons
    }

    /// On a face past its stand limit within the brace's hold, not walking down (ADR 0106).
    fn scrambles(&self, me: &Snapshot, steer: &Steer, pose: &Arc<ShipPose>, tick: i32) -> bool {
        if !self.rules.scramble_and_hang
            || snap::int(me, "state") != PlayerBody::Grounded as i32
            || snap::flag(me, "exhausted")
            || steer.move_ == Vec2::ZERO
            || !self.footing.borrow().scrambles(pose)
        {
            return false;
        }

        if self.let_go && tick - self.handed_at <= self.profile.reaction_ticks + 1 {
            return true;
        }

        let gravity = pose.ship_gravity(self.rules.gravity);
        let uphill = -Vec2::new(gravity.x, gravity.z).normalized();
        steer.move_.normalized().dot(uphill) > -self.profile.climb_across
    }

    /// Falling (not its own jump) or slipping at danger, a hold in reach (ADR 0106).
    fn catches(
        &self,
        seen: &Snapshot,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
        tick: i32,
    ) -> bool {
        if !self.rules.scramble_and_hang || snap::int(seen, "tick") <= self.handed_at {
            return false;
        }

        let state = snap::int(me, "state");
        let vel = snap::vec3(me, "vel");
        let aloft = state == PlayerBody::Airborne as i32;
        if snap::flag(me, "exhausted") {
            return false;
        }

        let loose = if aloft {
            !snap::flag(me, "jumped")
                && (self.dropped_at < 0 || tick - self.dropped_at > Ticks::RATE)
        } else {
            state == PlayerBody::Grounded as i32
                && Vec2::new(vel.x, vel.z).length() >= self.rules.hang_slide
                && self.footing.borrow().scrambles(pose)
                && self.slipping(me, mark, now_pos, pose)
        };
        if !loose {
            return false;
        }

        let surfaces = self.surfaces.borrow();
        let height = self.rules.height_at(&surfaces, now_pos);
        let hang = HangHolds::find(&surfaces, &self.rules, now_pos, height, aloft);
        let Some(hold) = HangHolds::of(&surfaces, &self.rules, hang) else {
            return false;
        };
        if !aloft {
            return true;
        }

        // Off her, only a hold it could pull up from: else it hangs till its arms run dry.
        let at = hold.nearest(Vec2::new(now_pos.x, now_pos.z));
        let hangs = HangHolds::beside(&hold, at, -1.0, self.rules.body_radius);
        let feet = Vec3::new(hangs.x, hold.hands - self.rules.body_height, hangs.y);
        let over = at + (hold.onto * self.rules.body_radius * 2.0);
        let deck = surfaces.platforms[hold.platform as usize].height;
        surfaces
            .standing(feet, over, deck, pose, &self.rules)
            .is_some()
    }

    /// Where Grab is held already, none for a tick first, so that it is a press.
    fn hand_press(&mut self, seen: &Snapshot, tick: i32, letting_go: bool) -> i32 {
        if (self.last_buttons & InputFrame::GRAB) != 0 || snap::int(seen, "tick") <= self.handed_at
        {
            self.last_buttons = 0;
            return 0;
        }

        self.handed_at = tick;
        self.let_go = letting_go;
        self.last_buttons = InputFrame::GRAB;
        InputFrame::GRAB
    }

    /// Ticks hung with no way up found, over a floor it may as well drop to.
    const HANG_MOST: i32 = Ticks::RATE * 5 / 2;

    fn over_a_dry_floor(&self, now_pos: Vec3, pose: &Arc<ShipPose>) -> bool {
        let surfaces = self.surfaces.borrow();
        let under = surfaces.landing(now_pos, Surfaces::NONE);
        under != Surfaces::NONE && pose.water_height(now_pos) < surfaces.height_at(under, now_pos)
    }

    /// Off her, pulls up onto the deck; on her, up a climbing hold, else lets go (ADR 0106).
    fn hang_on(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
        tick: i32,
    ) -> InputFrame {
        self.charge_held = 0;
        let hold = HangHolds::of(&self.surfaces.borrow(), &self.rules, snap::int(me, "hang"));
        let idle = InputFrame::new(self.seat, tick, Vec2i::ZERO, 0, self.look);
        let Some(hold) = hold else {
            self.last_buttons = 0;
            return idle;
        };
        if snap::int(me, "climb") > 0 {
            self.last_buttons = 0;
            return idle;
        }

        let gravity = pose.ship_gravity(self.rules.gravity);
        let uphill = -Vec2::new(gravity.x, gravity.z).normalized();
        let along = hold.along();
        let climbs = along.dot(uphill);
        let up_along = if climbs >= 0.0 { along } else { -along };
        let point = Vec2::new(now_pos.x, now_pos.z);
        let mut move_ = Vec2::ZERO;
        let mut buttons = 0;
        if snap::int(me, "state") == PlayerBody::Airborne as i32 {
            if self.hung_at < tick - 1 {
                self.hung_since = tick;
                if SimMath::abs(climbs) >= self.profile.climb_across {
                    self.along_way = SimMath::sign(climbs);
                }
            }

            // Up a climbing hold first, then to its end and back, to find room to pull up.
            self.hung_at = tick;
            let ahead = HangHolds::moved_along(&hold, point, 0.05 * self.along_way);
            if ahead.distance_to(hold.nearest(point)) <= 0.01 {
                self.along_way = -self.along_way;
            }

            move_ = (hold.onto + (along * self.along_way * 0.6)).normalized();
            if tick - self.hung_since >= Self::HANG_MOST && self.over_a_dry_floor(now_pos, pose) {
                buttons = self.hand_press(seen, tick, false);
                self.dropped_at = tick;
            }
        } else if SimMath::abs(climbs) >= self.profile.climb_across
            && HangHolds::moved_along(&hold, point, 0.05 * up_along.dot(along))
                .distance_to(hold.nearest(point))
                > 0.01
        {
            move_ = up_along;
        } else if !snap::flag(me, "exhausted") {
            buttons = self.hand_press(seen, tick, true);
            move_ = uphill;
        }

        if buttons == 0 && self.let_go && tick - self.handed_at <= self.profile.reaction_ticks + 1 {
            buttons = InputFrame::GRAB;
        }

        self.last_buttons = buttons;
        if move_ != Vec2::ZERO {
            self.turn_toward(move_);
        }

        InputFrame::new(
            self.seat,
            tick,
            InputFrame::quantize(move_),
            buttons,
            self.look,
        )
    }

    /// As its view shows them: what it holds and its bonuses' powers.
    fn mine(&self) -> Arc<SeatRules> {
        Arc::clone(&self.footing.borrow().seat_rules)
    }

    /// A new walk graph and all that reads it, every way it was going dropped.
    fn stand_on(&mut self, up: i32, pose: Option<&Arc<ShipPose>>) {
        let graph = self.floors.borrow_mut().graph(up, pose);
        if up == self.up && Shared::ptr_eq(&graph, &self.walk_graph) {
            return;
        }

        self.up = up;
        let parts = FloorParts::new(self.seat, up, &self.profile, &self.rules, &graph);
        self.walk_graph = graph;
        self.surfaces = parts.surfaces;
        self.footing = parts.footing;
        self.stair = parts.stair;
        self.floor_way = parts.floor_way;
        self.reckoning
            .stand_on(self.footing.clone(), self.surfaces.clone());
        self.targeting = parts.targeting;
        self.throws = parts.throws;
        self.swim = parts.swim;
        self.refuges = parts.refuges;
        self.roam.stand_on(self.walk_graph.clone());
        self.legs.clear();
        self.shut.forget();
        self.unstick.forget();
        self.perch = WalkGraph::NONE;
        self.goal = WalkGraph::NONE;
        self.refuge = WalkGraph::NONE;
        self.climbing = false;
        self.wading = false;
    }

    fn sent_in_by(&self, seen: &Snapshot, me: &Snapshot) -> i32 {
        let since = snap::int(seen, "tick") - snap::int(me, "last_hit_at");
        let by = snap::int(me, "last_hit_by");
        if by != -1 && since < Ticks::from_seconds(self.rules.credit_window) {
            by
        } else {
            self.feud
        }
    }

    /// What it swam for is let be a while: a bonus, its own way on, or a way out.
    fn swam_in_vain(&mut self, tick: i32) {
        if self.bonuses.swims_in_vain(tick) {
            return;
        }

        if self.wades_on && self.wading {
            self.wades_on = false;
        } else if self.swim.goal() != Vec3::INF {
            self.swim.lets_be(tick);
        }

        self.think_in = 0;
    }

    /// It presses on into the edge that stops it, which is what starts the climb.
    fn swim_out(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
        tick: i32,
    ) -> InputFrame {
        let presses =
            snap::int(me, "climb") == 0 && (self.bonuses.swims() || self.swim.goal() != Vec3::INF);
        if self.swim.gets_nowhere(now_pos, tick, presses) {
            self.swam_in_vain(tick);
        }

        if self.think_in <= 0 {
            // By its own rules: a ring slows the cold, a spare meter adds time.
            let seat_rules = Arc::clone(&self.footing.borrow().seat_rules);
            self.swim.find(
                snap::double(me, "cold") + self.bonuses.spare(me),
                now_pos,
                pose,
                &seat_rules,
            );

            // With nowhere to make for, the next look round can wait a second.
            self.think_in = if self.swim.goal() != Vec3::INF {
                self.profile.think_period
            } else {
                Ticks::RATE
            };
        }

        self.think_in -= 1;
        self.last_buttons = 0;
        self.charge_held = 0;

        // Holding Undertow, a seat standing over it within reach is pulled into the sea first.
        if let Some(frame) = self.undertow(seen, me, now_pos, tick) {
            return frame;
        }

        // A bonus afloat near enough comes first: swum to, looked at, taken (ADR 0105).
        if snap::int(me, "climb") == 0 {
            let surfaces = self.surfaces.borrow();
            let afloat = self.bonuses.swim_for(
                seen,
                me,
                now_pos,
                self.look,
                &surfaces,
                self.rules.swim_speed * self.mine().swim_pace,
                tick,
            );
            drop(surfaces);
            if let Some((at, press)) = afloat {
                let wish = Vec2::new(at.x - now_pos.x, at.z - now_pos.z);
                if wish.length() > self.rules.body_radius {
                    self.turn_toward(wish.normalized());
                }

                let walk = if wish.length() > self.rules.body_radius {
                    InputFrame::quantize(wish.normalized())
                } else {
                    Vec2i::ZERO
                };
                self.last_buttons = press;
                return InputFrame::new(self.seat, tick, walk, press, self.look);
            }
        }

        let toward = self
            .wades_on(me, now_pos, pose)
            .unwrap_or_else(|| self.swim.goal());
        if snap::int(me, "climb") > 0 || toward == Vec3::INF {
            return InputFrame::new(self.seat, tick, Vec2i::ZERO, 0, self.look);
        }

        let wish = Vec2::new(toward.x - now_pos.x, toward.z - now_pos.z).normalized();
        self.turn_toward(wish);
        InputFrame::new(self.seat, tick, InputFrame::quantize(wish), 0, self.look)
    }

    /// In over its head on the way it chose to wade: it swims on along it while it is warm.
    fn wades_on(&mut self, me: &Snapshot, now_pos: Vec3, pose: &Arc<ShipPose>) -> Option<Vec3> {
        let warm = snap::double(me, "cold") + self.bonuses.spare(me) > self.rules.cold_meter * 0.5;
        if !self.wades_on || !self.wading || self.legs.is_empty() || !warm {
            return None;
        }

        let sea = now_pos.with_y(pose.water_height(now_pos));
        let bottom = self.surfaces.borrow().landing(sea, Surfaces::NONE);
        let zone = self.walk_graph.borrow().zone_at(now_pos, bottom);
        let waypoint = self.waypoint(now_pos, bottom, zone, pose)?;
        // Round what a walk goes round: over a stairwell still dry it would drop in (ADR 0601).
        let feet = now_pos.with_y(self.surfaces.borrow().height_at(bottom, now_pos));
        let leg = self.legs.first();
        Some(self.floor_way.toward(feet, bottom, leg, waypoint))
    }

    /// Undertow (ADR 0111): turns to a seat its shove reaches up to, pressing once it would land.
    fn undertow(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        tick: i32,
    ) -> Option<InputFrame> {
        let up = self.mine().undertow;
        if up <= 0.0
            || self.pacing.spar > 0.0
            || snap::int(me, "climb") > 0
            || snap::int(me, "action") != PlayerAction::Idle as i32
            || snap::int(seen, "tick") <= self.pressed_at
        {
            return None;
        }

        let reach = self.rules.shove_reach + (self.rules.body_radius * 2.0);
        let way = |at: Vec3| Vec2::new(at.x - now_pos.x, at.z - now_pos.z).normalized();
        // Once turned to: one behind a wall or decks below would keep it there till the cold.
        let reached = |entry: &Snapshot, at: Vec3| {
            let look = match way(at) {
                Vec2::ZERO => self.look,
                way => InputFrame::quantize_yaw(way.angle()),
            };
            let it = (Some(entry), Some(at));
            lands_up(&self.rules, &self.surfaces, look, now_pos, it, up)
        };
        let victim = snap::records(seen, "seats").iter().find(|entry| {
            let at = snap::vec3(entry, "pos");
            snap::int(entry, "seat") != self.seat
                && snap::int(entry, "state") != PlayerBody::Swimming as i32
                && flat(now_pos, at) <= reach
                && reached(entry, at)
        })?;
        let at = snap::vec3(victim, "pos");
        self.turn_toward(way(at));
        let lands = lands_up(
            &self.rules,
            &self.surfaces,
            self.look,
            now_pos,
            (Some(&**victim), Some(at)),
            up,
        );
        let press = if lands { InputFrame::SHOVE } else { 0 };
        if lands {
            self.pressed_at = tick;
        }

        self.last_buttons = press;
        Some(InputFrame::new(
            self.seat,
            tick,
            Vec2i::ZERO,
            press,
            self.look,
        ))
    }

    fn think(&mut self, view: &mut BotView, me: &Snapshot, now_pos: Vec3, pose: &Arc<ShipPose>) {
        let seen = view.snapshot();
        let seen_tick = snap::int(&seen, "tick");
        let my_pos = snap::vec3(me, "pos");
        let my_surface = snap::int(me, "surface");
        self.roll_think();
        self.note_headway(&seen, me, my_pos, seen_tick);
        let mut ground = self.read_ground(&seen, me, my_pos, my_surface, pose, seen_tick);
        self.take_choices(&seen, me, &mut ground, pose);
        let mark = view.entry(self.target);
        let mark = mark.as_deref();
        self.climb_or_not(&mut ground, my_pos, my_surface, pose);
        self.press(me, mark, my_pos, &ground, pose);
        let swimmer = self.targeting.swimmer_near(&seen, my_pos);
        let sight = Sight {
            seen: &seen,
            me,
            mark,
            now_pos,
            pose,
        };
        self.does = self.arbitrate(&sight, swimmer, ground.highest);
        if self.does == Intent::Guard {
            self.target = swimmer;
        }

        let kept_goal = self.goal;
        self.set_goal(view, &seen, &ground);
        self.route(ground, kept_goal, my_pos, pose);
        self.round_when_stalled(seen_tick, now_pos, my_surface, pose);
    }

    /// The same draws, in the same order, every think.
    fn roll_think(&mut self) {
        let error = self.profile.aim_error_deg;
        self.aim_offset = SimMath::deg_to_rad(self.rng.randf_range(-error, error));
        self.reads_brace = self.rng.randf() < self.profile.brace_read;
        self.reads_charge = self.rng.randf() < self.profile.charge_read;
        self.wits = self.rng.randf();
        let lapse_chance =
            self.profile.mistake_rate * self.profile.think_period as f64 * Ticks::SECONDS_PER_TICK;
        let lapse_roll = self.rng.randf();
        let lapse_heading = Vec2::from_angle(self.rng.randf() * SimMath::TAU);
        if lapse_roll < lapse_chance && self.lapse == 0 {
            self.lapse = Ticks::from_seconds(self.profile.mistake_seconds);
            self.lapse_heading = lapse_heading;

            // The same roll, under the heedless share of the chance: no draw of its own.
            self.lapse_heedless = lapse_roll < lapse_chance * self.profile.heedless_lapses;
        }
    }

    fn note_headway(&mut self, seen: &Snapshot, me: &Snapshot, my_pos: Vec3, seen_tick: i32) {
        let moved = self.stood_at == Vec3::INF
            || flat(my_pos, self.stood_at) >= self.rules.body_radius * 0.1;
        let held = snap::int(me, "action") != PlayerAction::Idle as i32
            || snap::int(me, "stagger") > 0
            || snap::int(me, "hitstop") > 0
            || self.jostled(seen, my_pos);

        // Not before its view could show it walking: until then, standing is no news.
        let seen_walking = self.walking && seen_tick > self.walked_from;
        self.stuck = if seen_walking && !moved && !held {
            self.stuck + 1
        } else {
            0
        };
        self.stood_at = my_pos;
        self.headway.saw(my_pos, seen_walking, seen_tick);
        if self.headway.stalled_for(seen_tick) == 0 {
            self.wriggled = 0;
        }
        self.others_at.clear();
        for entry in snap::records(seen, "seats").iter() {
            self.others_at
                .insert(snap::int(entry, "seat"), snap::vec3(entry, "pos"));
        }
    }

    /// Sparring, nobody is shoved off a small perch: a full one is left for the next highest.
    fn with_room(
        &self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        highest: i32,
    ) -> i32 {
        if self.pacing.spar == 0.0 || highest == WalkGraph::NONE {
            return highest;
        }

        let my_zone = self.zone_of(Some(me));
        let seats = snap::records(seen, "seats");
        let mut full = Vec::new();
        let mut perch = highest;
        loop {
            let room = self.walk_graph.borrow().zone_area(perch) / Self::SPAR_ROOM;
            let ahead = seats
                .iter()
                .filter(|entry| {
                    let seat = snap::int(entry, "seat");
                    seat != self.seat
                        && (my_zone != perch || seat < self.seat)
                        && !snap::flag(entry, "out")
                        && self.zone_of(Some(entry)) == perch
                })
                .count();
            if (ahead as f64) < SimMath::max(room.floor(), 1.0) {
                return perch;
            }

            full.push(perch);
            let mut graph = self.walk_graph.borrow_mut();
            perch = graph.highest_but(found, pose, &full);
            let clear = self.rules.body_height * 2.0;
            if perch == WalkGraph::NONE || graph.lowest_above_water(perch, pose) < clear {
                return highest;
            }
        }
    }

    /// The ground its temper stands on: her highest, one of its own, or a deck by the water.
    fn own_perch(
        &self,
        seen: &Snapshot,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        (top, under): (i32, f64),
    ) -> i32 {
        let less = self.profile.perch_share_m;
        let by_water = self.profile.waterside > 0.0;
        if top == WalkGraph::NONE || (less == 0.0 && !by_water) {
            return top;
        }

        let kept = (self.perch, top);
        if by_water {
            let mut graph = self.walk_graph.borrow_mut();
            return graph.waterside(found, pose, kept, Self::PERCH_CLEAR);
        }

        let mut taken: IndexMap<i32, f64> = IndexMap::new();
        for entry in snap::records(seen, "seats").iter() {
            if snap::int(entry, "seat") != self.seat && !snap::flag(entry, "out") {
                *taken.entry(self.zone_of(Some(entry))).or_insert(0.0) += less;
            }
        }

        // As she founders, a low deck would only be left again.
        let clear = if under < self.profile.refuge_from {
            Self::PERCH_CLEAR
        } else {
            self.rules.body_height * 2.0
        };
        let mut graph = self.walk_graph.borrow_mut();
        graph.highest_apart(found, pose, &taken, kept, clear)
    }

    fn read_ground(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        my_pos: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
        seen_tick: i32,
    ) -> Ground {
        let mut again = std::mem::take(&mut self.found);
        self.shut.remember(seen_tick);
        again.dear = self.shut.all_let_be();
        let mut found = self.walk_graph.borrow_mut().search(
            my_pos,
            my_surface,
            pose,
            false,
            false,
            Some(again),
        );
        let under = self.footing.borrow().flooded_share(pose);
        let top = self.walk_graph.borrow_mut().highest_in(&mut found, pose);
        let highest = self.with_room(seen, me, &mut found, pose, top);
        let highest = self.own_perch(seen, &mut found, pose, (highest, under));
        self.perch = highest;

        // As the ship founders, the highest ground now may be where the water comes fastest.
        let mut refuge = highest;
        if under >= self.profile.refuge_from {
            self.refuge = self
                .refuges
                .choose(&mut found, pose, seen_tick, self.refuge);
            refuge = if self.refuge == top {
                highest
            } else {
                self.refuge
            };
        }

        let my_zone = self.zone_of(Some(me));
        let feet = pose.above_water(my_pos);
        let floor_height = self
            .walk_graph
            .borrow_mut()
            .floor_height(my_zone, my_pos, pose);

        // Its floor going under, and every dry way from it too: it wades out (BotRefuge).
        let onward = self.wading && self.goal != my_zone;
        let wade = self
            .refuges
            .wade_out(my_zone, my_pos, my_surface, pose, refuge, onward);
        refuge = match wade.last() {
            None => refuge,
            Some(last) => last.to_zone,
        };
        Ground {
            found,
            under,
            highest,
            refuge,
            my_zone,
            feet,
            floor_height,
            wade,
        }
    }

    fn take_choices(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        ground: &mut Ground,
        pose: &Arc<ShipPose>,
    ) {
        let stakes = Stakes {
            perch: ground.highest,
            refuge: ground.refuge,
            under: ground.under,
        };
        self.target = self.targeting.choose(
            seen,
            me,
            &mut ground.found,
            pose,
            stakes,
            (self.target, self.feud),
        );

        // Seen in the air, it keeps the ring or bonus it goes for, still there: a drop is no news.
        let takes = self.does == Intent::TakeBuoy || self.does == Intent::TakeBonus;
        if snap::int(me, "state") != PlayerBody::Airborne as i32
            || !takes
            || self.aim(seen).is_empty()
        {
            let graph = self.walk_graph.borrow();
            let to_a_buoy = (self.does == Intent::TakeBuoy, ground.under);
            self.buoy_score =
                self.props
                    .choose(seen, me, &mut ground.found, &graph, to_a_buoy, pose);
            let going = self.does == Intent::TakeBonus;
            self.bonus_score =
                self.bonuses
                    .choose(seen, me, &mut ground.found, &graph, pose, going);
        }

        let stalled = self.headway.stalled_for(snap::int(seen, "tick"))
            > Ticks::from_seconds(self.profile.detour_after_s) * 3;
        self.roam_score = self.roam.choose(
            seen,
            me,
            &mut ground.found,
            pose,
            &self.bonuses,
            (self.does == Intent::Roam, stalled, ground.under),
        );
    }

    /// From a floor near the water, until in its goal or, not foundering, a body's height clear.
    fn climb_or_not(
        &mut self,
        ground: &mut Ground,
        my_pos: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
    ) {
        let my_zone = ground.my_zone;

        // Going for a bonus, it reads its floor as it read its way: by the water in her now.
        let low = if !self.bonuses.goes() {
            ground.floor_height
        } else {
            let room = self.walk_graph.borrow().room_of(my_zone);
            self.bonuses.floor_held(room, my_pos, pose)
        };
        let clear =
            ground.under < self.profile.refuge_from && ground.floor_height > self.rules.body_height;
        let there = my_zone != WalkGraph::NONE && my_zone == self.goal;
        if self.climbing && (clear || (there && !self.surfaces.borrow().is_ramp(my_surface))) {
            self.climbing = false;
        }

        let climbed = self.climbing;
        self.climbing = self.climbing
            || (my_zone != WalkGraph::NONE
                && ground.refuge != my_zone
                && (low < self.profile.climb_margin_m
                    || (ground.under >= self.profile.refuge_from && {
                        let legs = self
                            .walk_graph
                            .borrow()
                            .route_in(&mut ground.found, ground.refuge);
                        self.refuges.going_under(&legs, pose, ground.feet)
                    })));
        if self.climbing && !climbed {
            self.refuges.calls_up(self.seen_tick);
        }
    }

    /// Called back up twice, it leaves what lies off its own deck till the water has said more.
    fn stays_up(&self, scores: &mut [f64], sight: &Sight<'_>) {
        let my_zone = self.zone_of(Some(sight.me));
        let at = |aim: Vec<Vec3>| {
            aim.first()
                .map_or(WalkGraph::NONE, |&stand| self.zone_to(stand))
        };
        for (does, zone) in [
            (Intent::Hunt, self.zone_of(sight.mark)),
            (Intent::LineUp, self.zone_of(sight.mark)),
            (Intent::TakeBuoy, at(self.props.aim(sight.seen))),
            (Intent::TakeBonus, at(self.bonuses.aim(sight.seen))),
            (Intent::Roam, self.roam.zone()),
        ] {
            if zone != my_zone {
                scores[does as usize] = 0.0;
            }
        }
    }

    fn zone_to(&self, stand: Vec3) -> i32 {
        let step = self.rules.step_height;
        let under = self.surfaces.borrow().under(stand, step, Surfaces::NONE);
        self.walk_graph.borrow().zone_at(stand, under)
    }

    fn press(
        &mut self,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        my_pos: Vec3,
        ground: &Ground,
        pose: &Arc<ShipPose>,
    ) {
        // On the perch with its target, it presses: it aims where the target goes.
        let my_zone = ground.my_zone;
        self.lead = 0.0;
        if mark.is_some()
            && my_zone != WalkGraph::NONE
            && (my_zone == ground.refuge || my_zone == ground.highest)
            && self.zone_of(mark) == my_zone
        {
            self.lead = self.profile.perch_lead;
        }

        // Late in the sinking it presses: closer to the edges, keener to go at someone.
        self.footing.borrow_mut().margin =
            self.profile.edge_margin_m * (1.0 - (self.profile.late_margin_share * ground.under));
        self.pacing.pace(ground.under);
        if self.pacing.spar == 0.0 {
            self.targeting.let_none_be();
        }

        let walk = self.rules.walk_speed
            * self.mine().pace
            * self.profile.think_period as f64
            * Ticks::SECONDS_PER_TICK;
        {
            let footing = self.footing.borrow();
            let reach = self.profile.edge_margin_m
                + walk
                + footing.slide_reach(pose, snap::vec3(me, "vel"));
            self.edges_near = footing.danger_within(self.edge_from, pose, reach)
                || (self.edge_also != self.edge_from
                    && footing.danger_within(self.edge_also, pose, reach));
        }

        let lines_up = self.profile.lineup_weight > self.profile.hunt_weight
            && mark.is_some_and(|mark| {
                !mark.contains_key(BotView::REMEMBERED)
                    && flat(my_pos, snap::vec3(mark, "pos")) < self.targeting.carry * 2.0
            });
        self.targeting
            .find_drop(if lines_up { mark } else { None }, pose);
    }

    fn set_goal(&mut self, view: &mut BotView, seen: &Snapshot, ground: &Ground) {
        match self.does {
            Intent::SeekHigh if !self.refuges.stays_up(self.seen_tick) => {
                self.goal = ground.highest;
            }
            Intent::SeekHigh | Intent::ClimbOut | Intent::Flee => self.goal = ground.refuge,
            Intent::Guard => self.goal = WalkGraph::NONE,
            Intent::Roam => self.goal = self.roam.zone(),
            Intent::TakeBuoy | Intent::TakeBonus => {
                // Gone since it chose to take it: no goal, and `take` hunts in its place.
                self.goal = match self.aim(seen).first() {
                    None => WalkGraph::NONE,
                    Some(&stand) => self.zone_to(stand),
                };
            }
            _ => {
                let entry = view.entry(self.target);
                self.goal = self.zone_of(entry.as_deref());
            }
        }
    }

    /// Kept while its goal stands and it is open: two ways of near one length do not swap.
    fn route(&mut self, ground: Ground, kept_goal: i32, my_pos: Vec3, pose: &Arc<ShipPose>) {
        let Ground {
            mut found,
            refuge,
            wade,
            ..
        } = ground;
        self.wading = !wade.is_empty() && self.goal == refuge;
        let legs = if self.wading {
            wade
        } else {
            self.walk_graph.borrow().route_in(&mut found, self.goal)
        };
        self.found = found;
        // Its way round to a point of its goal's zone leads through another: a route would turn back.
        if self.goal == kept_goal && self.legs.is_empty() && self.floor_way.holds(None, my_pos) {
            return;
        }

        if self.goal != kept_goal
            || legs.is_empty()
            || !self.walk_graph.borrow_mut().open(&self.legs, pose)
        {
            self.legs = legs;
        }
    }

    /// To a stair across its deck, through the rooms beside it; else round by the floor.
    fn round_when_stalled(
        &mut self,
        seen_tick: i32,
        now_pos: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
    ) {
        if self.headway.stalled_for(seen_tick) < Ticks::from_seconds(self.profile.detour_after_s) {
            return;
        }

        let by_rooms = self.headway.goes_round(seen_tick);
        if by_rooms && !self.legs.is_empty() && self.legs[0].ramp != WalkGraph::NONE {
            let way = self
                .walk_graph
                .borrow()
                .toward(&self.legs[0], now_pos, my_surface);
            let mut round_by = self
                .walk_graph
                .borrow_mut()
                .detour(now_pos, my_surface, way, pose);
            if !round_by.is_empty() {
                round_by.append(&mut self.legs);
                self.legs = round_by;
                return;
            }
        }

        self.floor_way.round_about();
    }

    /// None scoring, SeekHigh; on the highest already, Hunt at survival_hunt_scale instead.
    fn arbitrate(&mut self, sight: &Sight<'_>, swimmer: i32, highest: i32) -> Intent {
        let Sight {
            seen,
            me,
            mark,
            now_pos,
            pose,
        } = *sight;
        if let Some(urgent) = self.urgent(seen, me, mark, now_pos, pose, swimmer) {
            return urgent;
        }

        let mut scores = [0.0; Intent::COUNT as usize];
        if mark.is_none() {
            scores[Intent::SeekHigh as usize] = self.profile.wander_weight;
        } else if self.zone_of(Some(me)) != highest
            && self.footing.borrow().water_near(now_pos, pose)
        {
            scores[Intent::SeekHigh as usize] = 1.0;
        }

        if self.targeting.drop_way != Vec2::ZERO && self.targeting.drop_distance >= self.pacing.spar
        {
            scores[Intent::LineUp as usize] = self.profile.lineup_weight
                * (1.0 - (0.5 * self.targeting.drop_distance / self.targeting.carry))
                * self.pacing.pressing;
        }

        if mark.is_some() {
            scores[Intent::Hunt as usize] = self.profile.hunt_weight * self.pacing.pressing;
        }

        scores[Intent::TakeBuoy as usize] = self.buoy_score;
        scores[Intent::TakeBonus as usize] = self.bonus_score;
        scores[Intent::Roam as usize] = self.roam_score;
        let off_perch = self.targeting.off_perch(mark);
        if off_perch {
            scores[Intent::LineUp as usize] *= self.profile.survival_hunt_scale;
            scores[Intent::Hunt as usize] *= self.profile.survival_hunt_scale;
        }

        // One that keeps off the others stands its ground, with one of them on it or not.
        if off_perch || self.profile.keep_off_m > 0.0 {
            scores[Intent::SeekHigh as usize] = SimMath::max(
                scores[Intent::SeekHigh as usize],
                self.profile.wander_weight,
            );
        }

        if self.refuges.stays_up(self.seen_tick) {
            self.stays_up(&mut scores, sight);
        }

        let mut kept = self.does;
        if off_perch || !Self::SCORED.contains(&kept) {
            kept = Intent::SeekHigh;
        }

        let mut best = kept;
        for candidate in Self::SCORED {
            if scores[candidate as usize] > scores[best as usize] {
                best = candidate;
            }
        }

        if scores[kept as usize] > 0.0
            && scores[best as usize] <= scores[kept as usize] + self.profile.hysteresis
        {
            return kept;
        }

        if scores[best as usize] > 0.0 {
            best
        } else {
            Intent::SeekHigh
        }
    }

    /// In order of claim; None is the C#'s -1.
    fn urgent(
        &self,
        seen: &Snapshot,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
        swimmer: i32,
    ) -> Option<Intent> {
        let my_zone = self.zone_of(Some(me));

        // A brace, once read, is kept while the threat it answers is: it is not re-rolled.
        let bracing = self.reads_brace || self.does == Intent::Brace;
        if my_zone != WalkGraph::NONE && self.walk_graph.borrow_mut().doomed(my_zone, pose) {
            Some(Intent::Flee)
        } else if self.climbing {
            Some(Intent::ClimbOut)
        } else if self.rides(me, now_pos, pose) {
            Some(Intent::Ride)
        } else if self.slipping(me, mark, now_pos, pose) {
            Some(Intent::Recover)
        } else if bracing
            && !snap::flag(me, "exhausted")
            && self.footing.borrow().seat_rules.may_brace
            && self
                .targeting
                .threat(seen, me)
                .is_some_and(|threat| self.brace_rest == 0 || Self::winds_up(&threat))
        {
            Some(Intent::Brace)
        } else if swimmer != -1 {
            Some(Intent::Guard)
        } else {
            None
        }
    }

    fn steer_for(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> Steer {
        let mut steer = Steer::new();
        match self.does {
            Intent::SeekHigh | Intent::ClimbOut | Intent::Flee => {
                self.make_for_goal(&mut steer, seen, me, mark, now_pos, pose);
            }
            Intent::Roam => self.walk_her(&mut steer, me, now_pos, pose),
            Intent::LineUp => self.line_up(&mut steer, me, mark, now_pos, pose),
            Intent::Guard => self.walk_at(&mut steer, me, mark, now_pos, pose),
            Intent::Brace => self.brace(&mut steer, seen, me, mark, now_pos, pose),
            Intent::Recover => self.recover(&mut steer, me, mark, now_pos, pose),
            Intent::Ride => self.ride(&mut steer, me, mark, now_pos, pose),
            Intent::TakeBuoy | Intent::TakeBonus => {
                let aim = self.aim(seen);
                self.take(&mut steer, &aim, me, mark, now_pos, pose);
            }
            _ => self.hunt(&mut steer, me, mark, now_pos, pose),
        }

        steer
    }

    fn make_for_goal(
        &mut self,
        steer: &mut Steer,
        seen: &Snapshot,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        if self.follow_route(steer, me, now_pos, pose)
            || (self.goal == WalkGraph::NONE && self.up_its_stair(steer, me, now_pos, pose))
        {
            return;
        }

        if self.profile.keep_off_m > 0.0 {
            let away = self.targeting.away_from_all(seen, now_pos);
            if away == Vec2::ZERO {
                self.keeps_off = GivesWay::done();
                return;
            }

            steer.watch = -away;
            let (radius, tick) = (self.rules.body_radius, self.seen_tick);
            if !self.keeps_off.held(now_pos, away, radius, tick) {
                steer.move_ = self.footing.borrow().clear_heading(
                    now_pos,
                    away.normalized(),
                    &Self::NO_KEEP,
                    &Self::NO_KEEP,
                );
            }

            return;
        }

        if let Some(seen_mark) = mark {
            if self.zone_of(mark) == self.zone_of(Some(me)) {
                self.walk_at(steer, me, mark, now_pos, pose);
            } else {
                let mark_pos = snap::vec3(seen_mark, "pos");
                steer.watch = Vec2::new(mark_pos.x - now_pos.x, mark_pos.z - now_pos.z);
            }
        }
    }

    /// Every way off it under: to the end that stands highest, not down into the sea again.
    fn up_its_stair(
        &self,
        steer: &mut Steer,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        let surfaces = self.surfaces.borrow();
        let Some(ramp) = surfaces.ramp(snap::int(me, "surface")) else {
            return false;
        };

        let (start, end) = (ramp.end_point(0), ramp.end_point(1));
        let (top, foot) = if pose.above_water(start) > pose.above_water(end) {
            (start, end)
        } else {
            (end, start)
        };
        // Past its head, or it would stand on the slope, deeper than the deck a step on.
        let on = Vec2::new(top.x - foot.x, top.z - foot.z).normalized() * self.rules.body_radius;
        let way = Vec2::new(top.x + on.x - now_pos.x, top.z + on.y - now_pos.z);
        steer.move_ = way.normalized();
        steer.wades = true;
        true
    }

    /// Where it stands to take it, then where it lies; empty once it is gone.
    fn aim(&self, seen: &Snapshot) -> Vec<Vec3> {
        if self.does == Intent::TakeBuoy {
            self.props.aim(seen)
        } else {
            self.bonuses.aim(seen)
        }
    }

    /// To its roam's stop, where it stands a while and looks about.
    fn walk_her(&mut self, steer: &mut Steer, me: &Snapshot, now_pos: Vec3, pose: &Arc<ShipPose>) {
        if let Some(looks) = self.roam.looks() {
            steer.watch = looks;
            return;
        }

        if !self.stair.through(&self.legs, now_pos) && self.follow_route(steer, me, now_pos, pose) {
            return;
        }

        if let Some(stop) = self.roam.stop() {
            self.walk_onto(steer, me, now_pos, stop);
        }
    }

    /// At a pace reaching it in two view lags, so reckoning does not carry it round for good.
    fn walk_onto(&mut self, steer: &mut Steer, me: &Snapshot, now_pos: Vec3, stand: Vec3) {
        let off = flat(now_pos, stand);
        if off <= self.rules.body_radius * 0.5 {
            return;
        }

        let on = self
            .surfaces
            .borrow()
            .under(now_pos, self.rules.step_height, Surfaces::NONE);
        let surface = if on == Surfaces::NONE {
            snap::int(me, "surface")
        } else {
            on
        };
        let way = self.floor_way.toward(now_pos, surface, None, stand);
        let wish = Vec2::new(way.x - now_pos.x, way.z - now_pos.z).normalized();
        let lags = self.profile.reaction_ticks as f64
            * Ticks::SECONDS_PER_TICK
            * self.rules.walk_speed
            * 2.0;
        steer.move_ =
            self.footing
                .borrow()
                .clear_heading(now_pos, wish, &Self::NO_KEEP, &Self::NO_KEEP)
                * SimMath::min(1.0, off / lags);
    }

    fn take(
        &mut self,
        steer: &mut Steer,
        aim: &[Vec3],
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        if aim.is_empty() {
            self.hunt(steer, me, mark, now_pos, pose);
            return;
        }

        if !self.stair.through(&self.legs, now_pos) && self.follow_route(steer, me, now_pos, pose) {
            return;
        }

        let stand = aim[0];
        let at = aim[1];
        steer.watch = Vec2::new(at.x - now_pos.x, at.z - now_pos.z);
        self.walk_onto(steer, me, now_pos, stand);
    }

    fn hunt(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        if !self.follow_route(steer, me, now_pos, pose) {
            self.walk_at(steer, me, mark, now_pos, pose);
        }
    }

    /// A sixth of a turn round at a time, keeping clear of target and drop, till lined up.
    fn line_up(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        let drop_way = self.targeting.drop_way;
        let Some(seen_mark) = mark else {
            self.hunt(steer, me, mark, now_pos, pose);
            return;
        };
        if drop_way == Vec2::ZERO || self.follow_route(steer, me, now_pos, pose) {
            self.hunt(steer, me, mark, now_pos, pose);
            return;
        }

        let my_pos = snap::vec3(me, "pos");
        let mark_pos = snap::vec3(seen_mark, "pos");
        let from = Vec2::new(my_pos.x, my_pos.z);
        let at = Vec2::new(mark_pos.x, mark_pos.z);
        if SimMath::abs((at - from).angle_to(drop_way))
            <= SimMath::deg_to_rad(self.rules.shove_cone_deg)
        {
            self.walk_at(steer, me, mark, now_pos, pose);
            return;
        }

        let bearing = (from - at).angle();
        let turn = SimMath::clamp(
            SimMath::angle_difference(bearing, (-drop_way).angle()),
            -SimMath::TAU / 6.0,
            SimMath::TAU / 6.0,
        );
        let standoff = (self.rules.body_radius * 2.0) + self.rules.shove_reach;
        let point = at + (Vec2::from_angle(bearing + turn) * standoff);
        let keep_to = [
            snap::int(me, "surface"),
            snap::surface_on(seen_mark, self.piece()),
        ];
        let keep_zones = [self.zone_of(Some(me)), self.zone_of(mark)];
        steer.move_ = self.footing.borrow().clear_heading(
            my_pos,
            (point - from).normalized(),
            &keep_to,
            &keep_zones,
        );
        steer.watch = at - from;
        steer.hold_fire = true;
    }

    /// Holds its own shove while the threat is seen winding up; with none now, hunts.
    fn brace(
        &mut self,
        steer: &mut Steer,
        seen: &Snapshot,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        let threat = match self.targeting.threat(seen, me) {
            Some(threat) if !snap::flag(me, "exhausted") => threat,
            _ => {
                self.hunt(steer, me, mark, now_pos, pose);
                return;
            }
        };

        let my_pos = snap::vec3(me, "pos");
        let threat_pos = snap::vec3(&threat, "pos");
        steer.watch = Vec2::new(threat_pos.x - my_pos.x, threat_pos.z - my_pos.z);
        let action = snap::int(&threat, "action");
        if action == PlayerAction::Charge as i32 && self.wits < self.profile.charge_answer {
            return;
        }

        steer.buttons = InputFrame::BRACE;
        steer.hold_fire = Self::winds_up(&threat);
        let most = Ticks::from_seconds(self.profile.brace_most_s);
        self.braced = if steer.hold_fire { 0 } else { self.braced + 1 };
        if most > 0 && self.braced >= most {
            self.braced = 0;
            self.brace_rest = Ticks::from_seconds(self.profile.brace_rest_s);
            self.think_in = 0;
            if self.pacing.spar > 0.0 {
                self.targeting
                    .lets_be(snap::int(&threat, "seat"), snap::int(seen, "tick"));
            }
        }
    }

    /// Out of the reach of a seat it has stared down long enough, still facing it.
    fn backs_off(&self, steer: &mut Steer, seen: &Snapshot, me: &Snapshot, now_pos: Vec3) {
        let Some(threat) = self.targeting.threat(seen, me) else {
            return;
        };
        let at = snap::vec3(&threat, "pos");
        let away = Vec2::new(now_pos.x - at.x, now_pos.z - at.z).normalized();
        steer.watch = -away;
        steer.move_ =
            self.footing
                .borrow()
                .clear_heading(now_pos, away, &Self::NO_KEEP, &Self::NO_KEEP);
    }

    fn winds_up(threat: &Snapshot) -> bool {
        let action = snap::int(threat, "action");
        action == PlayerAction::Windup as i32 || action == PlayerAction::Charge as i32
    }

    /// Uphill, away from where the slope would carry it.
    fn recover(
        &self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        let gravity = pose.ship_gravity(self.rules.gravity);
        let uphill = -Vec2::new(gravity.x, gravity.z).normalized();
        let footing = self.footing.borrow();
        let away = BotFooting::away(&footing.dangers(&Margin {
            my_pos: now_pos,
            my_surface: snap::int(me, "surface"),
            pose,
            mark,
            stair_ahead: Vec2::ZERO,
            heed_drops: true,
            beyond: 0.0,
        }));
        steer.move_ = footing.clear_heading(
            now_pos,
            (uphill + away).normalized(),
            &Self::NO_KEEP,
            &Self::NO_KEEP,
        );
        if let Some(mark) = mark {
            steer.watch_seat(mark, now_pos);
        }
    }

    /// Away from the low side within ride_margin_m; else, the deck swinging, a brace; else hunt.
    fn ride(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        let lurch = pose.lurch_felt();
        let away = lurch != 0.0 && self.near_low_side(me, now_pos, pose, lurch);
        let way = -ShipPose::low_side(lurch);
        let (radius, tick) = (self.rules.body_radius, self.seen_tick);
        let held = away && self.rides.held(now_pos, way, radius, tick);
        if !away {
            self.rides = GivesWay::done();
        } else if !held {
            steer.move_ =
                self.footing
                    .borrow()
                    .clear_heading(now_pos, way, &Self::NO_KEEP, &Self::NO_KEEP);
            return;
        }

        if held || (pose.lurch != 0.0 && !snap::flag(me, "exhausted")) {
            if pose.lurch != 0.0 && !snap::flag(me, "exhausted") {
                steer.buttons = InputFrame::BRACE;
                steer.hold_fire = true;
            }

            if let Some(mark) = mark {
                steer.watch_seat(mark, now_pos);
            }

            return;
        }

        self.hunt(steer, me, mark, now_pos, pose);
    }

    /// False when no portal is left to go through.
    fn follow_route(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        // Near a stair, from its stepped walks (BotStair.Nears), so a turn at the head counts.
        let mut now_pos = now_pos;
        let stairs =
            self.seen_tick >= 0 && !self.legs.is_empty() && self.legs[0].ramp != WalkGraph::NONE;
        if stairs && !self.footing.borrow().slides(pose) {
            let stepped = self.reckoning.by_steps(me, self.seen_tick, now_pos);
            if self.stair.nears(&self.legs[0], stepped) {
                now_pos = stepped;
            }
        }

        let seen_surface = snap::int(me, "surface");
        let mut my_surface = seen_surface;
        let under = self
            .surfaces
            .borrow()
            .under(now_pos, self.rules.step_height, Surfaces::NONE);
        if under != Surfaces::NONE {
            my_surface = under;
        }

        let now_zone = self.walk_graph.borrow().zone_at(now_pos, my_surface);
        let Some(waypoint) = self.waypoint(now_pos, my_surface, now_zone, pose) else {
            return false;
        };

        let leg = self.legs[0].clone();
        let aim = self
            .floor_way
            .toward(now_pos, my_surface, Some(&leg), waypoint);
        let mut wish = Vec2::new(aim.x - now_pos.x, aim.z - now_pos.z).normalized();

        // Off a stair the route does not take first, by its end in the leg's zone.
        let on_stair = self.stair.heading(&leg, seen_surface, self.edge_from);
        if on_stair != Vec2::ZERO {
            // Onto and along a narrow stair's middle, by where its walks have taken it (BotStair).
            steer.move_ = on_stair;
            steer.heedless = true;
            return true;
        }

        let (stair, on_its_own, on_a_ramp) = {
            let surfaces = self.surfaces.borrow();
            let stair = if surfaces.is_ramp(seen_surface) {
                seen_surface
            } else {
                my_surface
            };
            let on_its_own =
                leg.ramp != WalkGraph::NONE && stair == surfaces.ramp_surface(leg.ramp);
            (stair, on_its_own, surfaces.is_ramp(stair))
        };
        if on_a_ramp && !on_its_own {
            let off = self.walk_graph.borrow().way_off(stair, leg.from_zone);
            if let Some(off) = off {
                if wish.dot(off.along) < 0.0 {
                    let past = self.walk_graph.borrow().toward(&off, now_pos, stair);
                    wish = Vec2::new(past.x - now_pos.x, past.z - now_pos.z).normalized();
                }
            }
        }

        steer.move_ =
            self.footing
                .borrow()
                .clear_heading(now_pos, wish, &Self::NO_KEEP, &Self::NO_KEEP);
        true
    }

    /// Off by this think's heading error, keeping to its zone and surface and the mark's.
    fn walk_at(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        let Some(seen_mark) = mark else {
            return;
        };

        let my_pos = snap::vec3(me, "pos");
        let mut mark_pos = snap::vec3(seen_mark, "pos");
        if !seen_mark.contains_key(BotView::REMEMBERED) {
            let mark_vel = snap::vec3(seen_mark, "vel");
            let ahead = self.lead * self.profile.reaction_ticks as f64 * Ticks::SECONDS_PER_TICK;
            mark_pos = mark_pos + (Vec3::new(mark_vel.x, 0.0, mark_vel.z) * ahead);
        }

        let waits_at = BotLifts::waits_at(
            &self.surfaces.borrow(),
            pose,
            (
                snap::int(me, "surface"),
                snap::surface_on(seen_mark, self.piece()),
            ),
            my_pos,
            self.rules.body_radius * 2.0,
        );
        if let Some(gate) = waits_at {
            if flat(my_pos, gate) < self.rules.body_radius {
                steer.watch = Vec2::new(mark_pos.x - my_pos.x, mark_pos.z - my_pos.z);
                return;
            }

            mark_pos = gate;
        }

        let at = self.footing.borrow().approach(my_pos, mark_pos, pose);
        let goal = self
            .floor_way
            .toward(my_pos, snap::int(me, "surface"), None, at);
        let wish = Vec2::new(goal.x - my_pos.x, goal.z - my_pos.z)
            .normalized()
            .rotated(self.aim_offset);
        let on = self
            .surfaces
            .borrow()
            .under(now, self.rules.step_height, Surfaces::NONE);
        let keep_to = [
            if on == Surfaces::NONE {
                snap::int(me, "surface")
            } else {
                on
            },
            snap::surface_on(seen_mark, self.piece()),
        ];
        let keep_zones = [self.zone_of(Some(me)), self.zone_of(mark)];
        steer.move_ = self
            .footing
            .borrow()
            .clear_heading(my_pos, wish, &keep_to, &keep_zones);
        steer.watch =
            Vec2::new(mark_pos.x - my_pos.x, mark_pos.z - my_pos.z).rotated(self.aim_offset);
    }

    /// Slow enough that a late reaction stops inside edge_margin_m; heedless minds water only.
    fn keep_off_edges(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        if !self.edges_near || self.out_of_the_wet(steer.move_, now_pos, pose) {
            return;
        }

        // On a walk too narrow for its margin it stands, not pushed off one side into the other.
        let stood = steer.move_ == Vec2::ZERO;
        if stood {
            if self.stuck * self.profile.think_period >= Self::WRIGGLE_TICKS {
                self.pinned_at = now_pos;
            }

            if flat(now_pos, self.pinned_at) < self.rules.body_radius * 0.5 {
                return;
            }
        }

        let my_surface = snap::int(me, "surface");
        let stair_ahead = self.stair.ahead(&self.legs, my_surface, now_pos, pose);
        let heed_drops = !steer.heedless;
        let footing = self.footing.borrow();
        let margin = Margin {
            my_pos: now_pos,
            my_surface,
            pose,
            mark,
            stair_ahead,
            heed_drops,
            beyond: 0.0,
        };
        let also = Margin {
            my_pos: self.edge_also,
            ..margin
        };
        let mut dangers = footing.dangers(&margin);
        if self.edge_also != now_pos {
            for danger in footing.dangers(&also) {
                if !dangers.contains(&danger) {
                    dangers.push(danger);
                }
            }
        }

        let mut move_ = steer.move_;
        let mut headed = false;
        if move_ != Vec2::ZERO {
            let heading = move_.normalized();
            headed = footing.danger_toward(&margin, heading);
            if !headed && self.edge_also != now_pos {
                headed = footing.danger_toward(&also, heading);
            }

            let ahead = now_pos + (Vec3::new(heading.x, 0.0, heading.y) * footing.margin);
            if !headed
                && self
                    .surfaces
                    .borrow()
                    .railed(now_pos, ahead, my_surface, &self.rules)
            {
                // Into a railing the walk slides along it: its probe vouches for nothing past it.
                for &danger in &dangers {
                    headed = headed || move_.dot(danger) > 0.0;
                }
            }
        }

        if dangers.is_empty() && !headed {
            return;
        }

        steer.unbrace();

        let mut away = BotFooting::away(&dangers);
        if headed {
            dangers.push(move_.normalized());
            for &danger in &dangers {
                move_ = move_ - (danger * SimMath::max(move_.dot(danger), 0.0));
            }

            away = BotFooting::away(&dangers);
        } else if move_ != Vec2::ZERO {
            away = away - (move_.normalized() * away.dot(move_.normalized()));
        }

        move_ = (away + move_).normalized();
        let mut cleared = footing.clear_heading(now_pos, move_, &Self::NO_KEEP, &Self::NO_KEEP);

        // Round a wall, if not toward more; edged into one, its own clear walk (by a side rail).
        if !headed && !cleared.is_equal_approx(move_) {
            cleared = steer.move_.normalized();
        }

        if !footing.danger_toward(&margin, cleared) {
            move_ = cleared;
        }

        // Walls hold it as far off as it gets; on a deck that slides, the push is what holds it.
        let (radius, tick) = (self.rules.body_radius, self.seen_tick);
        if stood && !footing.slides(pose) && self.off_edges.held(now_pos, move_, radius, tick) {
            return;
        }

        let reaction_s = self.profile.reaction_ticks as f64 * Ticks::SECONDS_PER_TICK;
        let top = self.rules.walk_speed * footing.seat_rules.pace;
        let stop_s = top / self.rules.ground_friction;
        let escape_speed = footing.margin / (reaction_s + stop_s);

        // Up a deck that slides it, slow is no safer: it would be carried back down (ADR 0598).
        let gravity = pose.ship_gravity(self.rules.gravity);
        let climbs = move_.dot(Vec2::new(gravity.x, gravity.z)) < 0.0;
        if climbs && footing.slides(pose) && !footing.danger_toward(&margin, move_) {
            steer.move_ = move_;
            return;
        }

        steer.move_ = move_.limit_length(escape_speed / top);
    }

    /// Its feet in the water and its way to where it is less deep: wet all round, that is no edge.
    fn out_of_the_wet(&self, move_: Vec2, now_pos: Vec3, pose: &Arc<ShipPose>) -> bool {
        let here = pose.above_water(now_pos);
        if here >= 0.0 || move_ == Vec2::ZERO {
            return false;
        }

        let way = move_.normalized();
        let ahead = now_pos + (Vec3::new(way.x, 0.0, way.y) * self.footing.borrow().margin);
        let surfaces = self.surfaces.borrow();
        let on = surfaces.under(ahead, self.rules.step_height, Surfaces::NONE);
        on != Surfaces::NONE
            && pose.above_water(ahead.with_y(BotFooting::feet_on(&surfaces, on, ahead))) > here
            && !surfaces.drops(now_pos, ahead, self.rules.step_height)
    }

    /// Of a whole cold meter: rested enough for a swim.
    const RESTED: f64 = 0.95;

    /// Metres over the water it rests at: lower, the next swell takes its feet first.
    const RESTS_OVER: f64 = 0.1;

    /// Dry, where its way leads off into water too deep to walk: it warms up before the swim.
    fn rests_first(
        &mut self,
        steer: &Steer,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        let goes = matches!(
            self.does,
            Intent::SeekHigh | Intent::ClimbOut | Intent::Roam | Intent::Recover
        );
        let way = steer.move_.normalized();
        if !goes || way == Vec2::ZERO || pose.above_water(now_pos) < Self::RESTS_OVER {
            return false;
        }

        let surfaces = self.surfaces.borrow();
        let radius = self.rules.body_radius;
        let deep = [2.0, 4.0, 6.0].iter().any(|far| {
            let ahead = now_pos + (Vec3::new(way.x, 0.0, way.y) * (radius * far));
            let floor = surfaces.landing(ahead, Surfaces::NONE);
            floor != Surfaces::NONE && {
                let on = ahead.with_y(BotFooting::feet_on(&surfaces, floor, ahead));
                pose.above_water(on) < -self.rules.wade_depth
            }
        });
        if !deep {
            return false;
        }

        if snap::double(me, "cold") < self.rules.cold_meter * Self::RESTED {
            return true;
        }

        self.swim.leaves(snap::int(me, "surface"), self.seen_tick);
        false
    }

    /// None while its view predates its last press, while busy, or while a spar forbids it.
    fn shove(&mut self, sight: &Sight<'_>, tick: i32) -> i32 {
        let Sight {
            seen,
            me,
            mark,
            now_pos,
            pose,
        } = *sight;
        if (self.last_buttons & InputFrame::SHOVE) != 0
            || snap::int(seen, "tick") <= self.pressed_at
        {
            return 0;
        }

        if snap::int(me, "action") != PlayerAction::Idle as i32 || snap::int(me, "stagger") > 0 {
            return 0;
        }

        let my_pos = snap::vec3(me, "pos");
        let lead = self.profile.shove_lead;
        let my_vel = snap::vec3(me, "vel");
        let runs_at = Vec2::new(my_vel.x, my_vel.z).length();
        if self.mine().tackle_share > 0.0 && runs_at >= self.mine().tackle_from {
            // Fast enough to bowl it over: a shove would only slow it (ADR 0109).
            return 0;
        }

        let windup_s = self.windup_ticks as f64 * Ticks::SECONDS_PER_TICK;
        let going = now_pos + (Vec3::new(my_vel.x, 0.0, my_vel.z) * windup_s);
        let from = my_pos.lerp(going, lead);
        let victim: Option<&Snapshot> = if self.lands(from, mark) {
            mark
        } else {
            snap::records(seen, "seats")
                .iter()
                .find(|entry| {
                    snap::int(entry, "seat") != self.seat && self.lands(from, Some(entry))
                })
                .map(|entry| &**entry)
        };

        let Some(victim) = victim else {
            return self.lies_in_wait(sight, tick);
        };

        let feuds = snap::int(victim, "seat") == self.feud;
        if self.pacing.spar > 0.0 && !feuds {
            let look = InputFrame::yaw_angle(self.look);
            let spar = self.pacing.spar;
            if self.targeting.spares(seen, from, look, victim, spar, pose) {
                return 0;
            }
        }

        let threat = self.targeting.threat(seen, me);
        let struck = self
            .throws
            .struck(victim, self.meets(victim), snap::int(seen, "tick"));
        let mut throw = None;
        if (self.pacing.spar == 0.0 || feuds) && self.wits < self.profile.throw_read {
            let mine = self.mine();
            let charges = threat.is_none()
                && mine.may_charge
                && !snap::flag(me, "exhausted")
                && snap::double(me, "stamina") >= self.rules.charge_cost;
            throw = self
                .throws
                .throw(from, &struck, mine.shove_mult, charges, pose);
        }

        if self.profile.minds_its_back && throw.is_none() {
            if let Some(threat) = threat {
                if snap::int(&threat, "seat") != snap::int(victim, "seat") {
                    // Another could be winding up behind it: a shove thrown now leaves it open.
                    return 0;
                }
            }
        }

        // A throw it reads too: four that moved nobody were misread.
        if !self.moves_it(victim, tick) {
            return 0;
        }

        self.pressed_at = tick;
        self.sends_way = Vec2::ZERO;
        if self.pacing.spar > 0.0 {
            self.aims_until = tick + self.windup_ticks;
        }

        if let Some(Throw::Quick(way)) = throw {
            self.aims_until = tick + self.windup_ticks;
            self.sends_way = way;
        }

        // Sparring, it never charges: a charge sends a body over a railing from metres off.
        let charge = (snap::flag(victim, "bracing") && self.reads_charge)
            || throw == Some(Throw::Charged)
            || self.props.steals_from(seen, victim);
        if charge && (self.pacing.spar == 0.0 || feuds) {
            self.charge_held = 1;
            self.waits_until = -1;
        }

        InputFrame::SHOVE
    }

    /// Shoves at a seat that stays within a stride of one place before it sees they do nothing.
    const FUTILE: i32 = 4;

    /// Whether shoves send it anywhere: one pinned to a wall is let be, not held there (ADR 0598).
    fn moves_it(&mut self, victim: &Snapshot, tick: i32) -> bool {
        let seat = snap::int(victim, "seat");
        let at = snap::vec3(victim, "pos");
        let same = seat == self.pinned.seat;
        if same && tick < self.pinned.let_be_until {
            return false;
        }

        let stands = same
            && flat(at, self.pinned.at) < self.rules.body_radius * 2.0
            && tick - self.pressed_at < Ticks::RATE * 3;
        if !stands {
            self.pinned = Pinned {
                seat,
                at,
                shoves: 0,
                let_be_until: -1,
            };
        }

        self.pinned.shoves += 1;
        if self.pinned.shoves <= Self::FUTILE {
            return true;
        }

        self.pinned.let_be_until = tick + Ticks::from_seconds(self.profile.spar_release_s);
        self.targeting.lets_be(seat, tick);
        self.think_in = 0;
        false
    }

    /// A seat a few strides off, where a charge would throw it: it charges now, for it to come in.
    fn lies_in_wait(&mut self, sight: &Sight<'_>, tick: i32) -> i32 {
        let Sight { seen, me, mark, .. } = *sight;
        let mine = self.mine();
        if self.wits >= self.profile.ambush_read
            || self.pacing.spar > 0.0
            || !mine.may_charge
            || snap::flag(me, "exhausted")
            || snap::double(me, "stamina") < self.rules.charge_cost
        {
            return 0;
        }

        let speed = self.rules.charged_knockback * mine.shove_mult;
        let awaited = mark
            .filter(|mark| self.awaits(sight, mark, speed))
            .or_else(|| {
                snap::records(seen, "seats")
                    .iter()
                    .find(|entry| self.awaits(sight, entry, speed))
                    .map(|entry| &**entry)
            });
        let Some(awaited) = awaited else {
            return 0;
        };

        self.pressed_at = tick;
        self.charge_held = 1;
        self.waits_for = snap::int(awaited, "seat");
        self.waits_until = tick + Ticks::from_seconds(self.profile.ambush_s);
        InputFrame::SHOVE
    }

    /// Seen on its feet within ambush_m, where a shove this fast from here would throw it.
    fn awaits(&self, sight: &Sight<'_>, entry: &Snapshot, speed: f64) -> bool {
        if snap::int(entry, "seat") == self.seat
            || snap::int(entry, "state") != PlayerBody::Grounded as i32
            || snap::flag(entry, "out")
            || entry.contains_key(BotView::REMEMBERED)
            || snap::surface_on(entry, self.piece()) == Surfaces::NONE
        {
            return false;
        }

        let at = self.meets(entry);
        let off = Vec2::new(at.x - sight.now_pos.x, at.z - sight.now_pos.z);
        if off.length() - (self.rules.body_radius * 2.0) > self.profile.ambush_m
            || SimMath::abs(at.y - sight.now_pos.y) > self.rules.step_height
            || self.walled_off(sight.now_pos, at)
        {
            return false;
        }

        let struck = self.throws.struck(entry, at, snap::int(sight.seen, "tick"));
        self.throws
            .sends(&struck, off.normalized(), speed, sight.pose)
    }

    /// What no shove passes stands between: its view holds seats it only hears, through a wall.
    fn walled_off(&self, from: Vec3, to: Vec3) -> bool {
        let surfaces = self.surfaces.borrow();
        let height = self.rules.height_at(&surfaces, from);
        surfaces.blocked(from, to, height, self.rules.step_height)
    }

    /// The way to the seat it holds a charge for, while it is in sight.
    fn waits_facing(&self, seen: &Snapshot, now_pos: Vec3, tick: i32) -> Option<Vec2> {
        if self.charge_held == 0 || tick >= self.waits_until {
            return None;
        }

        let seats = snap::records(seen, "seats");
        let awaited = seats.iter().find(|entry| {
            snap::int(entry, "seat") == self.waits_for && !entry.contains_key(BotView::REMEMBERED)
        })?;
        let at = self
            .throws
            .ahead(awaited, self.profile.reaction_ticks + 1, 1.0);
        let way = Vec2::new(at.x - now_pos.x, at.z - now_pos.z);
        (way != Vec2::ZERO && !self.walled_off(now_pos, at)).then_some(way)
    }

    /// Whether a charge let go this tick lands on anybody: it has no windup.
    fn lands_now(&self, seen: &Snapshot, now_pos: Vec3) -> bool {
        let ticks = self.profile.reaction_ticks + 1;
        snap::records(seen, "seats").iter().any(|entry| {
            let at = Some(self.throws.ahead(entry, ticks, 1.0));
            let (rules, surfaces) = (&self.rules, &self.surfaces);
            snap::int(entry, "seat") != self.seat
                && lands_up(rules, surfaces, self.look, now_pos, (Some(entry), at), 0.0)
        })
    }

    /// Held till full, or let go once its view shows the press went unheeded.
    fn hold_charge(&mut self, seen: &Snapshot, me: &Snapshot, now_pos: Vec3, tick: i32) -> i32 {
        let unheeded = snap::int(seen, "tick") > self.pressed_at
            && snap::int(me, "action") == PlayerAction::Idle as i32;
        let waits = tick < self.waits_until && !self.lands_now(seen, now_pos);
        if (self.charge_held >= self.charge_full_ticks && !waits) || unheeded {
            self.charge_held = 0;
            self.waits_until = -1;
            return 0;
        }

        self.charge_held += 1;
        InputFrame::SHOVE
    }

    fn lands(&self, from: Vec3, entry: Option<&Snapshot>) -> bool {
        let at = entry.map(|entry| self.meets(entry));
        let (rules, surfaces) = (&self.rules, &self.surfaces);
        lands_up(rules, surfaces, self.look, from, (entry, at), 0.0)
    }

    /// Where its shove would meet a body, pressed now; its view's old place without a lead.
    fn meets(&self, entry: &Snapshot) -> Vec3 {
        let ticks = self.profile.reaction_ticks + self.windup_ticks;
        self.throws.ahead(entry, ticks, self.profile.shove_lead)
    }

    /// A crowd, not a wall; one as still as the bot is jammed with it: stepping aside frees both.
    fn jostled(&self, seen: &Snapshot, my_pos: Vec3) -> bool {
        snap::records(seen, "seats").iter().any(|entry| {
            let seat = snap::int(entry, "seat");
            let pos = snap::vec3(entry, "pos");
            seat != self.seat
                && !snap::flag(entry, "out")
                && my_pos.distance_to(pos) < self.rules.body_radius * 4.0
                && match self.others_at.get(&seat) {
                    None => true,
                    Some(&was) => flat(pos, was) >= self.rules.body_radius * 0.1,
                }
        })
    }

    /// The low side within ride_margin_m, or the deck swinging and stamina to brace with.
    fn rides(&self, me: &Snapshot, now_pos: Vec3, pose: &Arc<ShipPose>) -> bool {
        let lurch = pose.lurch_felt();
        if lurch == 0.0 {
            return false;
        }

        self.near_low_side(me, now_pos, pose, lurch)
            || (pose.lurch != 0.0 && !snap::flag(me, "exhausted"))
    }

    /// ride_margin_m plus a body's radius; a drop counts railed or not.
    fn near_low_side(
        &self,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
        lurch: f64,
    ) -> bool {
        let reach = self.profile.ride_margin_m + self.rules.body_radius;
        self.footing.borrow().edge_toward(
            now_pos,
            snap::int(me, "surface"),
            ShipPose::low_side(lurch),
            reach,
            pose,
            true,
        ) < f64::INFINITY
    }

    /// Past the grip angle toward danger within margin and slide reach (BotFooting.Slipping).
    fn slipping(
        &self,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        self.edges_near
            && self.footing.borrow().slipping(
                now_pos,
                snap::vec3(me, "vel"),
                snap::int(me, "surface"),
                pose,
                mark,
            )
    }

    /// A fresh route when it strayed, except while it goes round by the floor.
    fn waypoint(
        &mut self,
        my_pos: Vec3,
        my_surface: i32,
        my_zone: i32,
        pose: &Arc<ShipPose>,
    ) -> Option<Vec3> {
        while !self.legs.is_empty() {
            let leg = &self.legs[0];
            let on_its_ramp = leg.ramp != WalkGraph::NONE
                && my_surface == self.surfaces.borrow().ramp_surface(leg.ramp);
            if on_its_ramp || my_zone == leg.from_zone || self.stair.at_head(leg, my_pos) {
                break;
            }

            if my_zone == leg.to_zone {
                self.legs.remove(0);
                continue;
            }

            if self.floor_way.holds(Some(leg), my_pos) {
                break;
            }

            // The ways it lets be count here too: else the two searches send it to and fro.
            self.legs = self.walk_graph.borrow_mut().route_round(
                my_pos,
                my_surface,
                self.goal,
                pose,
                self.wading,
                &self.shut.all_let_be(),
            );
            self.replans += 1;
            break;
        }

        let leg = self.legs.first()?;
        Some(self.walk_graph.borrow().toward(leg, my_pos, my_surface))
    }

    /// And lets go of a brace: rooted, it would be knocked down.
    fn out_of_cargo(
        &self,
        steer: &mut Steer,
        seen: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        let dodge = self
            .dodge
            .way_out(seen, now_pos, pose, &self.surfaces.borrow());
        if dodge == Vec2::ZERO {
            return;
        }

        steer.unbrace();

        steer.move_ = dodge;
    }

    /// At most the turn rate a tick; no heading keeps it.
    fn turn_toward(&mut self, heading: Vec2) {
        if heading == Vec2::ZERO {
            return;
        }

        let most = SimMath::round_to_int(
            self.profile.turn_rate_deg / 360.0
                * InputFrame::YAW_STEPS as f64
                * Ticks::SECONDS_PER_TICK,
        );
        let mut turn = SimMath::pos_mod(
            InputFrame::quantize_yaw(heading.angle()) - self.look,
            InputFrame::YAW_STEPS,
        );
        if turn * 2 > InputFrame::YAW_STEPS {
            turn -= InputFrame::YAW_STEPS;
        }

        self.look = SimMath::pos_mod(
            self.look + SimMath::clamp_i32(turn, -most, most),
            InputFrame::YAW_STEPS,
        );
    }

    fn zone_of(&self, entry: Option<&Snapshot>) -> i32 {
        match entry {
            None => WalkGraph::NONE,
            Some(entry) => self.walk_graph.borrow().zone_at(
                snap::vec3(entry, "pos"),
                snap::surface_on(entry, self.piece()),
            ),
        }
    }

    fn piece(&self) -> i32 {
        self.up / Faces::UP_COUNT
    }
}
