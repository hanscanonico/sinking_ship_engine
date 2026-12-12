//! A bot is a player: it reads a BotView and answers an InputFrame, rolling only its own stream.
//! Every think_period ticks one arbiter picks an intent (the first urgent one whose reason holds,
//! else the best scored, kept unless beaten by the hysteresis); between thinks it steers to it.

use crate::ai::bot_bonuses::BotBonuses;
use crate::ai::bot_floor_way::BotFloorWay;
use crate::ai::bot_floors::BotFloors;
use crate::ai::bot_footing::{BotFooting, Margin};
use crate::ai::bot_headway::BotHeadway;
use crate::ai::bot_pacing::BotPacing;
use crate::ai::bot_profile::BotProfile;
use crate::ai::bot_props::BotProps;
use crate::ai::bot_reckoning::BotReckoning;
use crate::ai::bot_refuge::BotRefuge;
use crate::ai::bot_stair::BotStair;
use crate::ai::bot_swim::BotSwim;
use crate::ai::bot_targeting::{BotTargeting, Stakes};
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

/// One bot's brain. Urgent intents: SwimOut, Flee, ClimbOut, Ride, Recover, Brace, Guard; scored:
/// SeekHigh, LineUp, Hunt, TakeBuoy, TakeBonus. Every tick it dodges cargo, keeps edge_margin_m off
/// water and open edges, and shoves; it presses only once its view shows its last press.
pub struct BotBrain {
    pub seat: i32,
    /// What the bot does, as its last think chose it.
    pub does: Intent,
    /// The seat it goes at, or -1 for none.
    pub target: i32,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    /// Its way out of a sliding crate's path.
    dodge: CargoDodge,
    /// Its props, and the lifebuoy it goes for as the last think scored it.
    props: BotProps,
    buoy_score: f64,
    /// The bonuses aboard and its own, and its score as the last think chose it.
    bonuses: BotBonuses,
    bonus_score: f64,
    /// The floors of the frame it stands in (BotFloors), and that frame's.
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
    aim_offset: f64,
    think_in: i32,
    last_buttons: i32,
    /// The look this brain last sent, or -1 before its first: it turns from there no faster than its profile's turn rate.
    look: i32,
    /// Whether this think's reads came up: brace against a windup, charge a brace.
    reads_brace: bool,
    reads_charge: bool,
    /// Ticks this charge has been held for; 0 when not charging.
    charge_held: i32,
    charge_full_ticks: i32,
    /// The tick of its last shove press, -1 for none.
    pressed_at: i32,
    /// The tick of its last Grab press to catch or let go of a hold (ADR 0106), -1 for none; and
    /// whether that press let go, Grab then held to scramble on.
    handed_at: i32,
    let_go: bool,
    /// Which way along a level hold it goes hand over hand hanging off her, looking for room to
    /// pull up (ADR 0106): 1 along it, -1 back; turned at its end.
    along_way: f64,
    /// The tick a shove pressed sparring leaves its windup, -1 for none: its look is held till then.
    aims_until: i32,
    windup_ticks: i32,
    /// The last tick it holds Brace for a kick it threw (Brace kick, ADR 0111), -1 for none; and
    /// a shove's active ticks, which the hold lasts past the windup.
    kick_until: i32,
    active_ticks: i32,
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

/// What the bot sees this tick: the view's snapshot, its own entry and its mark's, where it
/// reckons it stands now, her pose.
#[derive(Clone, Copy)]
struct Sight<'a> {
    seen: &'a Snapshot,
    me: &'a Snapshot,
    mark: Option<&'a Snapshot>,
    now_pos: Vec3,
    pose: &'a Arc<ShipPose>,
}

/// What a think reads of the ground where the bot stands (BotBrain::read_ground): the walk graph
/// searched from there, the share of her under, her highest zone, its refuge, zone and heights.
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
            swim: BotSwim::new(graph.clone(), Arc::clone(rules), Arc::clone(profile)),
            refuges: BotRefuge::new(graph.clone(), Arc::clone(profile)),
            surfaces,
            footing,
        }
    }
}

/// Whether a shove from a point, looking a yaw, lands on the seat an entry describes as it was seen, on surfaces under the rules (BotBrain.Lands).
fn lands_from(
    rules: &BrawlRules,
    surfaces: &Shared<Surfaces>,
    look: i32,
    from: Vec3,
    entry: Option<&Snapshot>,
) -> bool {
    lands_up(rules, surfaces, look, from, entry, 0.0)
}

/// As lands_from, the shove reaching `up` metres higher over its thrower's feet (Undertow).
fn lands_up(
    rules: &BrawlRules,
    surfaces: &Shared<Surfaces>,
    look: i32,
    from: Vec3,
    entry: Option<&Snapshot>,
    up: f64,
) -> bool {
    let Some(entry) = entry else {
        return false;
    };
    if snap::flag(entry, "out") || entry.contains_key(BotView::REMEMBERED) {
        return false;
    }

    let surfaces = surfaces.borrow();
    let pos = snap::vec3(entry, "pos");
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

fn flat(a: Vec3, b: Vec3) -> f64 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

impl Steer {
    fn new() -> Self {
        Steer {
            move_: Vec2::ZERO,
            watch: Vec2::ZERO,
            buttons: 0,
            heedless: false,
            hold_fire: false,
        }
    }
}

impl BotBrain {
    /// How many intents there are.
    const INTENTS: i32 = 12;

    const SCORED: [Intent; 5] = [
        Intent::SeekHigh,
        Intent::LineUp,
        Intent::Hunt,
        Intent::TakeBuoy,
        Intent::TakeBonus,
    ];

    const NO_KEEP: [i32; 0] = [];

    /// How much of a unit walk or hold must run uphill for it to climb: under it, it runs across
    /// the slope (ADR 0106).
    const ACROSS: f64 = 0.3;

    /// rng is this seat's own stream, SeedStreams' (match seed, seat); bonusRules the match's (MatchConfig.BonusRules), null for a match without bonuses.
    /// C# defaults: bonusRules = null.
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
            floors,
            up,
            surfaces: parts.surfaces,
            walk_graph,
            footing: parts.footing,
            stair: parts.stair,
            floor_way: parts.floor_way,
            targeting: parts.targeting,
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
            charge_held: 0,
            charge_full_ticks,
            pressed_at: -1,
            handed_at: -1,
            let_go: false,
            along_way: 1.0,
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

    /// How many times it has searched the walk graph afresh because it strayed off the route it had — every one a full search; only counted, never read by its play.
    pub fn replans(&self) -> i32 {
        self.replans
    }

    /// How much work its next decision looks to be (InputSource::weight): a think, the most;
    /// a look for its way over the floor; else a step along what it has. Read, never acted on.
    pub fn weight(&self) -> u32 {
        let thinks = if self.think_in <= 0 { 2 } else { 0 };
        let looks = u32::from(self.floor_way.looks_next());
        thinks + looks
    }

    /// What it knows of the props aboard: for the tests that read it (C#'s reflection on `_props`).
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
            self.does = Intent::SwimOut;
            return self.swim_out(&seen, &me, now_pos, &pose, tick);
        }

        if snap::int(&me, "hang") != 0 {
            return self.hang_on(&seen, &me, now_pos, &pose, tick);
        }

        let mut mark = view.entry(self.target);
        if self.does == Intent::SwimOut {
            // Out of the sea: a fresh look round on deck.
            self.think_in = 0;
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
        let mark = mark.as_deref();
        let steer = self.steer(&seen, &me, mark, now_pos, &pose);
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
            self.turn_toward(if steer.watch != Vec2::ZERO {
                steer.watch
            } else {
                steer.move_
            });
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

    /// Stands the bot on what its view shows — the footing of the frame up under the view's pose, the seat rules, the floors as a player sees them — and reckons where it is now, and where it keeps the edges from.
    fn stand(&mut self, up: i32, seen: &Snapshot, me: &Snapshot, pose: &Arc<ShipPose>) -> Vec3 {
        self.stand_on(up, Some(pose));
        let seat_rules = self.props.rules(seen);
        self.footing.borrow_mut().seat_rules = seat_rules;

        // As a player sees them, for the footing's probes too: broken railings, crates.
        self.floors.borrow_mut().honour(self.up, pose, seen);

        // The route is followed from where its seen velocity carries it (near a stair, its own
        // walks); edges are kept from where its walks have carried it, which a turn since cannot
        // hide, and past the grip angle, where it slides whatever it walks, from both.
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

    /// Its walk and look this tick: as its intent steers it, unless a lapse takes it; turned aside while it stands still, out of a crate's way, then off the edges.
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
        }

        if self.stuck >= 2 && steer.move_ != Vec2::ZERO {
            steer.move_ = steer.move_.rotated(if self.stuck % 4 < 2 {
                SimMath::PI * 0.5
            } else {
                -SimMath::PI * 0.5
            });
        }

        // Out of a crate's way, then off the edges: edge-keeping has the last word — wading
        // out, off the water only in a lapse. Standing still, it dodges none: a crate the slope
        // pins against it is coming for good, and dodging it held it there (ADR 0059).
        if !steer.heedless && self.stuck < 2 {
            self.out_of_cargo(&mut steer, seen, now_pos, pose);
        }

        self.footing.borrow_mut().heed_water = !self.wading || self.lapse > 0;
        let edge_from = self.edge_from;
        self.keep_off_edges(&mut steer, me, mark, edge_from, pose);
        steer
    }

    /// The buttons it presses this tick: a grab for what it goes to take, else a charge it holds, else a shove, else what its steer pressed.
    fn buttons(&mut self, sight: &Sight<'_>, steer: &Steer, tick: i32) -> i32 {
        let Sight {
            seen,
            me,
            mark,
            now_pos,
            pose,
        } = *sight;
        let mut buttons = steer.buttons;

        // A Grab press goes alone: a shove pressed with it would start its windup, and a body
        // winding up takes nothing.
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

        if grab == 0 && self.catches(seen, me, mark, now_pos, pose) {
            // Sliding or falling at the water or an edge, a hold in reach (ADR 0106).
            return self.hand_press(seen, tick, false);
        }

        if grab != 0 {
            return grab;
        }

        if self.charge_held > 0 {
            buttons = self.hold_charge(seen, me);
            if self.mine().kick > 1.0 {
                self.kick_until = tick + self.active_ticks;
            }
        } else if !steer.hold_fire {
            let shove = self.shove(seen, me, mark, tick, pose);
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

    /// Whether it holds Grab to scramble (ADR 0106): on its feet with stamina, on a face past its
    /// stand limit and within the brace's hold, walking up it or across, not down; and on, Grab
    /// held, once its last press let go of a hold, until its view shows that.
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
        steer.move_.normalized().dot(uphill) > -Self::ACROSS
    }

    /// Whether a Grab press now would catch a hold that keeps it from the water or an edge (ADR
    /// 0106): falling, not from a jump of its own, or sliding at the hold's least speed toward
    /// danger (Slipping), a railing or an open edge in its reach (HangHolds::find).
    fn catches(
        &self,
        seen: &Snapshot,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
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

        // Off her, only a hold it could pull itself up from where it would catch it: else it
        // hangs till its arms run dry and falls all the same.
        let at = hold.nearest(Vec2::new(now_pos.x, now_pos.z));
        let hangs = HangHolds::beside(&hold, at, -1.0, self.rules.body_radius);
        let feet = Vec3::new(hangs.x, hold.hands - self.rules.body_height, hangs.y);
        let over = at + (hold.onto * self.rules.body_radius * 2.0);
        let deck = surfaces.platforms[hold.platform as usize].height;
        surfaces
            .standing(feet, over, deck, pose, &self.rules)
            .is_some()
    }

    /// The buttons of a Grab press to catch a hold or, `letting_go`, let go of one: none for a tick
    /// first where Grab is held already, so that it is a press.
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

    /// Hanging by a hold (ADR 0106): off her, it presses onto the deck to pull itself up, along
    /// the hold uphill as it goes; on her deck, hand over hand up a hold that climbs, else it lets
    /// go to scramble on. Pulling itself up, it presses nothing.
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
            // Onto her deck, and along the hold: up one that climbs, else on till its end and back,
            // so that where there is no room to pull up it finds some.
            let way = if SimMath::abs(climbs) >= Self::ACROSS {
                up_along
            } else {
                let ahead = HangHolds::moved_along(&hold, point, 0.05 * self.along_way);
                if ahead.distance_to(hold.nearest(point)) <= 0.01 {
                    self.along_way = -self.along_way;
                }
                along * self.along_way
            };
            move_ = (hold.onto + (way * 0.6)).normalized();
        } else if SimMath::abs(climbs) >= Self::ACROSS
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

    /// Its own rules as its view shows them (SeatRules): what it holds and its bonuses' powers.
    fn mine(&self) -> Arc<SeatRules> {
        Arc::clone(&self.footing.borrow().seat_rules)
    }

    /// Finds its way on the floors of a footing under a pose (BotFloors) from now: a new walk graph, and all that reads it, with every way it was going dropped.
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
        self.swim = parts.swim;
        self.refuges = parts.refuges;
        self.legs.clear();
        self.goal = WalkGraph::NONE;
        self.refuge = WalkGraph::NONE;
        self.climbing = false;
        self.wading = false;
    }

    /// In the sea: nothing to press while a climb is under way; else for the way out the last think found (BotSwim), through the open water or the portal on the way to it first, looking where it swims. It presses on into the edge that stops it, which is what starts the climb.
    fn swim_out(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
        tick: i32,
    ) -> InputFrame {
        if self.think_in <= 0 {
            // By its own rules: more time to swim, holding a ring that slows the cold, or with a
            // spare meter unspent.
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
                self.rules.swim_speed * self.mine().pace,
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

        let toward = self.swim.goal();
        if snap::int(me, "climb") > 0 || toward == Vec3::INF {
            return InputFrame::new(self.seat, tick, Vec2i::ZERO, 0, self.look);
        }

        let wish = Vec2::new(toward.x - now_pos.x, toward.z - now_pos.z).normalized();
        self.turn_toward(wish);
        InputFrame::new(self.seat, tick, InputFrame::quantize(wish), 0, self.look)
    }

    /// In the sea holding Undertow (ADR 0111), not climbing and done sparring: at a seat out of
    /// the water its shove from here reaches up to, turned toward it, a Shove pressed once its
    /// look would land it; none while its view predates its last press or there is no such seat.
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
        let victim = snap::records(seen, "seats").iter().find(|entry| {
            snap::int(entry, "seat") != self.seat
                && !snap::flag(entry, "out")
                && snap::int(entry, "state") != PlayerBody::Swimming as i32
                && !entry.contains_key(BotView::REMEMBERED)
                && flat(now_pos, snap::vec3(entry, "pos")) <= reach
                && snap::vec3(entry, "pos").y - now_pos.y < self.rules.body_height + up
        })?;
        let at = snap::vec3(victim, "pos");
        self.turn_toward(Vec2::new(at.x - now_pos.x, at.z - now_pos.z).normalized());
        let lands = lands_up(
            &self.rules,
            &self.surfaces,
            self.look,
            now_pos,
            Some(&**victim),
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

    /// Rolls this think's heading error, reads and lapse from the bot's own stream — the same draws, in the same order, every think — then picks its target, its intent and the route to the intent's goal.
    fn think(&mut self, view: &mut BotView, me: &Snapshot, now_pos: Vec3, pose: &Arc<ShipPose>) {
        let seen = view.snapshot();
        let seen_tick = snap::int(&seen, "tick");
        let my_pos = snap::vec3(me, "pos");
        let my_surface = snap::int(me, "surface");
        self.roll_think();
        self.note_headway(&seen, me, my_pos, seen_tick);
        let mut ground = self.read_ground(me, my_pos, my_surface, pose, seen_tick);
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
        self.route(ground, kept_goal, pose);
        self.round_when_stalled(seen_tick, now_pos, my_surface, pose);
    }

    /// This think's draws from the bot's own stream, every think in the same order: its aim's error, its reads of a brace and a charge, and the roll and heading of a lapse.
    fn roll_think(&mut self) {
        let error = self.profile.aim_error_deg;
        self.aim_offset = SimMath::deg_to_rad(self.rng.randf_range(-error, error));
        self.reads_brace = self.rng.randf() < self.profile.brace_read;
        self.reads_charge = self.rng.randf() < self.profile.charge_read;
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

    /// Whether it moved since its last think, walking and not held — stuck counts the thinks it did not — its headway, and where it saw every other seat.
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
        self.others_at.clear();
        for entry in snap::records(seen, "seats").iter() {
            self.others_at
                .insert(snap::int(entry, "seat"), snap::vec3(entry, "pos"));
        }
    }

    /// The ground it reads from where it stands: the walk graph searched from there, how much of her is under, her highest zone, its refuge, its zone and floor, and the way out wading.
    fn read_ground(
        &mut self,
        me: &Snapshot,
        my_pos: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
        seen_tick: i32,
    ) -> Ground {
        let again = std::mem::take(&mut self.found);
        let mut found = self.walk_graph.borrow_mut().search(
            my_pos,
            my_surface,
            pose,
            false,
            false,
            Some(again),
        );
        let under = self.footing.borrow().flooded_share(pose);
        let highest = self.walk_graph.borrow_mut().highest_in(&mut found, pose);

        // As the ship founders, the highest ground now may be where the water comes fastest.
        let mut refuge = highest;
        if under >= self.profile.refuge_from {
            self.refuge = self
                .refuges
                .choose(&mut found, pose, seen_tick, self.refuge);
            refuge = self.refuge;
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

    /// Its target, and the lifebuoy and bonus worth going for.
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
        self.target = self
            .targeting
            .choose(seen, me, &mut ground.found, pose, stakes, self.target);

        // Seen in the air, it keeps the ring or bonus it goes for, still there: a drop is no news.
        let takes = self.does == Intent::TakeBuoy || self.does == Intent::TakeBonus;
        if snap::int(me, "state") != PlayerBody::Airborne as i32
            || !takes
            || self.aim(seen).is_empty()
        {
            let graph = self.walk_graph.borrow();
            self.buoy_score =
                self.props
                    .choose(seen, me, &mut ground.found, &graph, ground.under, pose);
            let going = self.does == Intent::TakeBonus;
            self.bonus_score =
                self.bonuses
                    .choose(seen, me, &mut ground.found, &graph, pose, going);
        }
    }

    /// Whether it climbs: until it stands where it was making for — off its feet, it stands nowhere — or, the ship not yet foundering, on a floor a body's height out of the sea's reach; from a floor within its margin of the water, or one going under on the way to its refuge.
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
    }

    /// How hard it presses: its lead on a perch shared with its target, its edge margin and pacing as she sinks, whether edges are near, and the drop it lines its target up for.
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

        // Late in the sinking, with few dry decks left, it presses: closer to the edges, and
        // keener to go at someone than to keep its ground.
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

    /// The zone its intent makes for.
    fn set_goal(&mut self, view: &mut BotView, seen: &Snapshot, ground: &Ground) {
        match self.does {
            Intent::SeekHigh => self.goal = ground.highest,
            Intent::ClimbOut | Intent::Flee => self.goal = ground.refuge,
            Intent::Guard => self.goal = WalkGraph::NONE,
            Intent::TakeBuoy | Intent::TakeBonus => {
                let aim = self.aim(seen);
                let under_aim =
                    self.surfaces
                        .borrow()
                        .under(aim[0], self.rules.step_height, Surfaces::NONE);
                self.goal = self.walk_graph.borrow().zone_at(aim[0], under_aim);
            }
            _ => {
                let entry = view.entry(self.target);
                self.goal = self.zone_of(entry.as_deref());
            }
        }
    }

    /// The route to its goal, kept_goal the one it had: the route it has, while its goal stands and every portal on it is open — two ways of near one length do not swap it from one to the other at every think — else the one found now, or its way out wading.
    fn route(&mut self, ground: Ground, kept_goal: i32, pose: &Arc<ShipPose>) {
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
        if self.goal != kept_goal
            || legs.is_empty()
            || !self.walk_graph.borrow_mut().open(&self.legs, pose)
        {
            self.legs = legs;
        }
    }

    /// No headway for a while: on the way to a stair across its deck, nor round by the floor, round through the rooms beside it; else a way round by the floor.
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

    /// The arbiter: the first urgent intent whose reason holds, else the best scored, the current
    /// one kept unless beaten by the hysteresis; with none scoring, SeekHigh. Standing on the
    /// highest already, it hunts instead, at survival_hunt_scale.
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

        let mut scores = [0.0; Self::INTENTS as usize];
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
        let off_perch = self.targeting.off_perch(mark);
        if off_perch {
            scores[Intent::LineUp as usize] *= self.profile.survival_hunt_scale;
            scores[Intent::Hunt as usize] *= self.profile.survival_hunt_scale;
            scores[Intent::SeekHigh as usize] = SimMath::max(
                scores[Intent::SeekHigh as usize],
                self.profile.wander_weight,
            );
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

    /// The first of the urgent intents whose reason holds, in order of claim, or none (C#: -1).
    fn urgent(
        &mut self,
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
            && self.targeting.threat(seen, me).is_some()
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
                self.make_for_goal(&mut steer, me, mark, now_pos, pose);
            }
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

    /// Along the route to its goal; there, at a target that has come up into its zone, or holding, looking at its target.
    fn make_for_goal(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        if self.follow_route(steer, me, now_pos, pose) {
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

    /// Where it stands to take what its take intent goes for, then where that lies — the lifebuoy (BotProps) or the bonus (BotBonuses) — as a snapshot has it; empty once that is gone.
    fn aim(&self, seen: &Snapshot) -> Vec<Vec3> {
        if self.does == Intent::TakeBuoy {
            self.props.aim(seen)
        } else {
            self.bonuses.aim(seen)
        }
    }

    /// Along the route to what it goes to take, aim; there, to where it stands to take it, at a
    /// pace reaching it in two view lags (so reckoning does not carry it round it for good),
    /// looking at it; that gone from its view, hunting.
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
        let off = flat(now_pos, stand);
        if off > self.rules.body_radius * 0.5 {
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
    }

    /// Along the route to its target's zone; there, at it.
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

    /// Round its target, a shove's reach off it, toward the far side from the drop — at most a sixth of a turn round it at a time, so the circle keeps clear of the target and of the drop — holding its shove until the target stands between it and the drop; then at it.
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

    /// Rooted, looking at the seat that could be winding up at it — and holding its own shove while that one is seen winding up — or, with no such seat now, hunting.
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
        steer.buttons = InputFrame::BRACE;
        let action = snap::int(&threat, "action");
        steer.hold_fire =
            action == PlayerAction::Windup as i32 || action == PlayerAction::Charge as i32;
    }

    /// Uphill, and away from the water or the edge the slope would carry it to.
    fn recover(
        &mut self,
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
            let mark_pos = snap::vec3(mark, "pos");
            steer.watch = Vec2::new(mark_pos.x - now_pos.x, mark_pos.z - now_pos.z);
        }
    }

    /// Told of a lurch: away from the side it will put down while that side is within ride_margin_m; else, with the deck swinging, a brace where it stands; else hunting.
    fn ride(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        let lurch = if pose.lurch_warning != 0.0 {
            pose.lurch_warning
        } else {
            pose.lurch
        };
        if lurch != 0.0 && self.near_low_side(me, now_pos, pose, lurch) {
            steer.move_ = self.footing.borrow().clear_heading(
                now_pos,
                -ShipPose::low_side(lurch),
                &Self::NO_KEEP,
                &Self::NO_KEEP,
            );
            return;
        }

        if pose.lurch != 0.0 && !snap::flag(me, "exhausted") {
            steer.buttons = InputFrame::BRACE;
            steer.hold_fire = true;
            if let Some(mark) = mark {
                let mark_pos = snap::vec3(mark, "pos");
                steer.watch = Vec2::new(mark_pos.x - now_pos.x, mark_pos.z - now_pos.z);
            }

            return;
        }

        self.hunt(steer, me, mark, now_pos, pose);
    }

    /// Toward the next point on the route — round by the floor where a walk straight there would not get through (BotFloorWay) — round what stands in the way; false when there is no portal left to go through.
    fn follow_route(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        // From where its seen velocity carried it: a doorway is narrower than the reaction lag
        // would overshoot. Near a stair, from where its walks stepped it (BotStair.Nears), so a
        // turn at the head counts; off a stair's foot it is off the stair, whatever the view says.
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

        // Down a stair the route does not take is into another zone, whose route is back up
        // it: on one — as it sees itself or reckons — with the way on back across it, off it
        // first by its end in the leg's zone.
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

    /// At a mark — round by the floor where a walk straight at it would not get there (BotFloorWay) — off by this think's heading error, looking at it, keeping to its own zone and surface — the one it reckons it stands on now — and the mark's.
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

    /// Turns a steer's walk away from water and open edges within edge_margin_m, slow enough that a
    /// late reaction stops inside it, and drops a brace there. A clear walk is only edged sideways;
    /// one headed at an edge keeps nothing toward any. A heedless walk minds water only.
    fn keep_off_edges(
        &mut self,
        steer: &mut Steer,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) {
        if !self.edges_near {
            return;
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

        if steer.buttons == InputFrame::BRACE {
            steer.buttons = 0;
            steer.hold_fire = false;
        }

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

        let reaction_s = self.profile.reaction_ticks as f64 * Ticks::SECONDS_PER_TICK;
        let top = self.rules.walk_speed * footing.seat_rules.pace;
        let stop_s = top / self.rules.ground_friction;
        let escape_speed = footing.margin / (reaction_s + stop_s);
        steer.move_ = move_.limit_length(escape_speed / top);
    }

    /// A shove at whoever one would land on, target first: a charge at a bracing one on the read,
    /// else a tap. None while its view predates its last press, while busy, while a spar would send
    /// anyone at an edge, or, minding its back, while another seat could land one.
    fn shove(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        mark: Option<&Snapshot>,
        tick: i32,
        pose: &Arc<ShipPose>,
    ) -> i32 {
        if (self.last_buttons & InputFrame::SHOVE) != 0
            || snap::int(seen, "tick") <= self.pressed_at
        {
            return 0;
        }

        if snap::int(me, "action") != PlayerAction::Idle as i32 || snap::int(me, "stagger") > 0 {
            return 0;
        }

        let my_pos = snap::vec3(me, "pos");
        let victim: Option<&Snapshot> = if self.lands(my_pos, mark) {
            mark
        } else {
            snap::records(seen, "seats")
                .iter()
                .find(|entry| {
                    snap::int(entry, "seat") != self.seat && self.lands(my_pos, Some(entry))
                })
                .map(|entry| &**entry)
        };

        let Some(victim) = victim else {
            return 0;
        };

        if self.pacing.spar > 0.0 {
            let look = InputFrame::yaw_angle(self.look);
            let spar = self.pacing.spar;
            if self
                .targeting
                .spares(seen, my_pos, look, victim, spar, pose)
            {
                return 0;
            }
        }

        if self.profile.minds_its_back {
            if let Some(threat) = self.targeting.threat(seen, me) {
                if snap::int(&threat, "seat") != snap::int(victim, "seat") {
                    // Another could be winding up behind it: a shove thrown now leaves it open.
                    return 0;
                }
            }
        }

        self.pressed_at = tick;
        if self.pacing.spar > 0.0 {
            self.aims_until = tick + self.windup_ticks;
        }

        // Sparring, it never charges: a charge sends a body over a railing from metres off.
        let charge = (snap::flag(victim, "bracing") && self.reads_charge)
            || self.props.steals_from(seen, victim);
        if charge && self.pacing.spar == 0.0 {
            self.charge_held = 1;
        }

        InputFrame::SHOVE
    }

    /// A charge under way: held until it is full, then let go — or let go at once once its view, caught up with the press, shows the press went unheeded.
    fn hold_charge(&mut self, seen: &Snapshot, me: &Snapshot) -> i32 {
        let unheeded = snap::int(seen, "tick") > self.pressed_at
            && snap::int(me, "action") == PlayerAction::Idle as i32;
        if self.charge_held >= self.charge_full_ticks || unheeded {
            self.charge_held = 0;
            return 0;
        }

        self.charge_held += 1;
        InputFrame::SHOVE
    }

    /// Whether a shove from a point, where the bot looks, lands on the seat an entry describes as it was seen.
    fn lands(&self, from: Vec3, entry: Option<&Snapshot>) -> bool {
        lands_from(&self.rules, &self.surfaces, self.look, from, entry)
    }

    /// Whether another seat within a body's width of touching a point has moved since the last think: a walk it holds back is a crowd, not a wall. One standing as still as the bot is jammed with it, and stepping aside is the way out for both.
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

    /// Whether a lurch gives the bot a reason to ride it: the side it puts down within ride_margin_m, or the deck swinging and stamina to brace with.
    fn rides(&self, me: &Snapshot, now_pos: Vec3, pose: &Arc<ShipPose>) -> bool {
        let lurch = if pose.lurch_warning != 0.0 {
            pose.lurch_warning
        } else {
            pose.lurch
        };
        if lurch == 0.0 {
            return false;
        }

        self.near_low_side(me, now_pos, pose, lurch)
            || (pose.lurch != 0.0 && !snap::flag(me, "exhausted"))
    }

    /// Whether walking ride_margin_m — and a body's radius — toward the side a lurch puts down meets the water or a drop, railed or not.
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

    /// Whether the deck, tilted past the grip angle, would carry the bot toward water or an open edge within its edge margin and its slide's reach (BotFooting.Slipping).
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

    /// The next point toward the goal: past the portals already gone through, or by a fresh route
    /// when the bot has strayed, except while it goes round by the floor; None with no portal left.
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

            self.legs = self.walk_graph.borrow_mut().route(
                my_pos,
                my_surface,
                self.goal,
                pose,
                self.wading,
            );
            self.replans += 1;
            break;
        }

        let leg = self.legs.first()?;
        Some(self.walk_graph.borrow().toward(leg, my_pos, my_surface))
    }

    /// Turns a steer's walk out of the path of a crate seen sliding at the bot, and lets go of a brace: rooted, it would be knocked down. Edges are kept after it.
    fn out_of_cargo(
        &mut self,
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

        if steer.buttons == InputFrame::BRACE {
            steer.buttons = 0;
            steer.hold_fire = false;
        }

        steer.move_ = dodge;
    }

    /// Turns the look toward a heading by at most the profile's turn rate in one tick; no heading keeps it.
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

    /// The walk graph's zone for the seat an entry describes; WalkGraph.None for none.
    fn zone_of(&self, entry: Option<&Snapshot>) -> i32 {
        match entry {
            None => WalkGraph::NONE,
            Some(entry) => self.walk_graph.borrow().zone_at(
                snap::vec3(entry, "pos"),
                snap::surface_on(entry, self.piece()),
            ),
        }
    }

    /// The piece of her its floors are of now.
    fn piece(&self) -> i32 {
        self.up / Faces::UP_COUNT
    }
}
