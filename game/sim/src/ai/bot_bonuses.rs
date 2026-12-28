//! A bot and the bonuses as its delayed view shows them; nothing here rolls the bot's stream.

use crate::ai::bot_profile::BotProfile;
use crate::ai::snap;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::bonus_state::BonusState;
use crate::brawl_rules::BrawlRules;
use crate::faces::Up;
use crate::grab_reach::{GrabReach, Grabber};
use crate::input_frame::InputFrame;
use crate::player_state::{PlayerBody, PlayerState};
use crate::prop_state::PropState;
use crate::rect2::Rect2;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Water as its view shows it, never the timeline's; unlike for a ring, it goes down for one.
#[derive(Clone, Debug)]
pub struct BotBonuses {
    /// BonusState.id; -1 for none.
    pub target: i32,
    seat: i32,
    profile: Arc<BotProfile>,
    range: f64,
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    reach: Option<GrabReach>,
    kinds: Vec<Arc<BonusKind>>,
    holdable: Vec<i32>,
    pressed_at: i32,
    /// With its shortest way so far, when it last got nearer, and those it lets be (ADR 0113).
    chasing: i32,
    nearest: f64,
    nearer_at: i32,
    /// The tick it left off going for it, or -1.
    paused_at: i32,
    forsaken: Vec<(i32, i32)>,
    /// By bonus, the times it gave one up: each time it lets it be twice as long (ADR 0306).
    gave_up: Vec<(i32, u32)>,
    /// Metres.
    target_far: f64,
}

fn aboard(seen: &Snapshot) -> Vec<BonusState> {
    snap::records(seen, "bonuses")
        .iter()
        .map(|entry| BonusState::from_dict(entry))
        .collect()
}

impl BotBonuses {
    pub fn new(
        seat: i32,
        profile: Arc<BotProfile>,
        rules: Arc<BrawlRules>,
        layout: Arc<ShipLayout>,
        bonus_rules: Option<Arc<BonusRules>>,
    ) -> Self {
        let hull = layout
            .structure
            .as_ref()
            .map_or(0.0, |structure| structure.length());
        let range = profile.bonus_range(hull);
        let (reach, kinds) = match &bonus_rules {
            Some(bonus_rules) => (
                Some(GrabReach::new(
                    Arc::clone(&layout),
                    Arc::clone(&rules),
                    Some(Arc::clone(bonus_rules)),
                )),
                bonus_rules.kinds.clone(),
            ),
            None => (None, Vec::new()),
        };
        let holdable = GrabReach::holdable_of(&layout);
        BotBonuses {
            target: -1,
            seat,
            profile,
            range,
            rules,
            layout,
            reach,
            kinds,
            holdable,
            pressed_at: -1,
            chasing: -1,
            nearest: f64::INFINITY,
            nearer_at: 0,
            paused_at: -1,
            forsaken: Vec::new(),
            gave_up: Vec::new(),
            target_far: f64::INFINITY,
        }
    }

    /// `going`: no nearer for a while, it lets that one be (ADR 0113); score or 0.
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        graph: &WalkGraph,
        pose: &Arc<ShipPose>,
        going: bool,
    ) -> f64 {
        let now = snap::int(seen, "tick");
        self.forsaken.retain(|&(_, until)| until > now);
        let best = self.choose_among(seen, me, found, graph, pose);
        // Doing something else a while (a brace) stops the count: it does not start it again.
        if !going && self.target != -1 && self.target == self.chasing {
            if self.paused_at == -1 {
                self.paused_at = now;
            }

            return best;
        }

        if self.target == -1 || !going || self.target != self.chasing {
            self.chasing = if going { self.target } else { -1 };
            self.nearest = self.target_far;
            self.nearer_at = now;
            self.paused_at = -1;
            return best;
        }

        if self.paused_at != -1 {
            self.nearer_at += now - self.paused_at;
            self.paused_at = -1;
        }

        if self.target_far < self.nearest - self.profile.bonus_nearer_m {
            self.nearest = self.target_far;
            self.nearer_at = now;
        } else if self.profile.bonus_give_up_s > 0.0
            && now - self.nearer_at >= Ticks::from_seconds(self.profile.bonus_give_up_s)
        {
            // And every other lying by it: what kept it off one keeps it off them.
            let times = self.given_up_again(self.target);
            let long = Ticks::from_seconds(self.profile.bonus_forsake_s) << (times - 1);
            let until = now + long;
            let bonuses = snap::records(seen, "bonuses");
            let at_of = |entry: &Snapshot| BonusState::point_of(entry, &self.layout);
            let given_up = bonuses
                .iter()
                .find(|entry| snap::int(entry, "id") == self.target)
                .and_then(|entry| at_of(entry));
            for entry in bonuses.iter() {
                let by_it = match (given_up, at_of(entry)) {
                    (Some(given_up), Some(at)) => {
                        at.distance_to(given_up) <= self.profile.bonus_by_it_m
                    }
                    _ => false,
                };
                let id = snap::int(entry, "id");
                if id == self.target || by_it {
                    self.forsaken.push((id, until));
                }
            }

            self.chasing = -1;
            self.paused_at = -1;
            return self.choose_among(seen, me, found, graph, pose);
        }

        best
    }

    /// Metres round a bonus within which others nearer to it than itself make a crowd.
    const CROWD_M: f64 = 2.0;

    /// Others by a bonus and nearer to it, as many as a crowd: a third body jams a cabin (ADR 0306).
    const CROWD: usize = 2;

    fn crowded(&self, seen: &Snapshot, at: Vec3, my_pos: Vec3) -> bool {
        let mine = Vec2::new(at.x - my_pos.x, at.z - my_pos.z).length();
        let within = SimMath::min(mine, Self::CROWD_M);
        let nearer = snap::records(seen, "seats")
            .iter()
            .filter(|other| {
                let pos = snap::vec3(other, "pos");
                snap::int(other, "seat") != self.seat
                    && !snap::flag(other, "out")
                    && SimMath::abs(pos.y - at.y) < self.rules.body_height
                    && Vec2::new(at.x - pos.x, at.z - pos.z).length() < within
            })
            .count();
        nearer >= Self::CROWD
    }

    /// Another seat it sees is nearer to a bonus, and so likely to have it first.
    fn nearer(&self, seen: &Snapshot, at: Vec3, my_pos: Vec3) -> bool {
        let mine = at.distance_to(my_pos);
        snap::records(seen, "seats").iter().any(|other| {
            snap::int(other, "seat") != self.seat
                && snap::int(other, "state") == PlayerBody::Grounded as i32
                && snap::vec3(other, "pos").distance_to(at) < mine
        })
    }

    /// Most doublings of the time it lets a bonus be: 15 s grows to 16 minutes, past any match.
    const MOST_DOUBLINGS: u32 = 7;

    /// How many times it has now given this one up.
    fn given_up_again(&mut self, id: i32) -> u32 {
        match self.gave_up.iter_mut().find(|(one, _)| *one == id) {
            Some((_, times)) => {
                *times = (*times + 1).min(Self::MOST_DOUBLINGS);
                *times
            }
            None => {
                self.gave_up.push((id, 1));
                1
            }
        }
    }

    /// Best by worth less distance, its way clear of the water; always none off her decks.
    fn choose_among(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        graph: &WalkGraph,
        pose: &Arc<ShipPose>,
    ) -> f64 {
        self.target = -1;
        self.target_far = f64::INFINITY;
        if self.reach.is_none()
            || snap::int(me, "state") != PlayerBody::Grounded as i32
            || found.is_empty()
        {
            return 0.0;
        }

        if snap::ints(seen, "up")[snap::int(me, "piece") as usize] != Up::Deck as i32 {
            return 0.0;
        }

        let my_pos = snap::vec3(me, "pos");
        let my_piece = snap::int(me, "piece");
        let range = self.range * self.finding(me);
        let surfaces = graph.surfaces();
        let mut best = 0.0;
        for entry in snap::records(seen, "bonuses").iter() {
            if snap::flag(entry, "afloat") || snap::int(entry, "piece") != my_piece {
                continue;
            }

            // Every copy gives the whole of what one gives (ADR 0104).
            let gain = self.worth(snap::int(entry, "kind"));
            let Some(at) = BonusState::point_of(entry, &self.layout) else {
                continue;
            };
            let on = surfaces
                .borrow()
                .under(at, self.rules.step_height, Surfaces::NONE);
            let zone = graph.zone_at(at, on);
            let id = snap::int(entry, "id");
            let let_be = self.forsaken.iter().any(|&(forsaken, _)| forsaken == id);
            if gain <= 0.0 || zone == WalkGraph::NONE || let_be || self.crowded(seen, at, my_pos) {
                continue;
            }

            // Past its range, it need not know how far: the search stops there.
            let walked = found.cost_to(zone, range);
            if walked == f64::INFINITY {
                continue;
            }

            let far = walked + Vec2::new(at.x - my_pos.x, at.z - my_pos.z).length();
            if far > range
                || self.waits_long(seen, entry, far / self.rules.walk_speed)
                || !self.clear(graph, found, zone, at, pose)
            {
                continue;
            }

            let walk = self.profile.bonus_walk_share * far / range;
            let mut score = self.profile.bonus_weight * gain * (1.0 - walk);
            if self.profile.bonus_yield > 0.0 && self.nearer(seen, at, my_pos) {
                score *= 1.0 - self.profile.bonus_yield;
            }

            if score > best {
                best = score;
                self.target = id;
                self.target_far = far;
            }
        }

        best
    }

    /// Range added by the Finders it holds (BotProfile.finding, ADR 0111).
    pub fn finding(&self, me: &Snapshot) -> f64 {
        let finds: i32 = snap::ints(me, "bonuses")
            .iter()
            .map(|&kind| self.kinds[kind as usize].finds)
            .sum();
        self.profile.finding(finds)
    }

    /// One knocked loose opening a settle after it gets there it lets lie, not stand on (ADR 0113).
    fn waits_long(&self, seen: &Snapshot, entry: &Snapshot, seconds: f64) -> bool {
        let Some(reach) = &self.reach else {
            return false;
        };
        let opens = BonusState::from_dict(entry).open_to(self.seat, &reach.waits);
        self.opens_long_after(opens, snap::int(seen, "tick"), seconds)
    }

    fn opens_long_after(&self, opens: i32, now: i32, seconds: f64) -> bool {
        let Some(reach) = &self.reach else {
            return false;
        };
        opens > now
            && Ticks::to_seconds(opens - now) - seconds > Ticks::to_seconds(reach.waits.settle)
    }

    /// `kind`: index among the match's kinds, -1 for none (BotProfile.WorthOf).
    pub fn worth(&self, kind: i32) -> f64 {
        if kind == -1 {
            return 0.0;
        }

        self.profile.worth_of(&self.kinds[kind as usize])
    }

    pub fn goes(&self) -> bool {
        self.target != -1
    }

    /// None when taken, lost, afloat or none chosen.
    pub fn target(&self, seen: &Snapshot) -> Option<Arc<Snapshot>> {
        if self.target == -1 {
            return None;
        }

        snap::records(seen, "bonuses")
            .iter()
            .find(|entry| snap::int(entry, "id") == self.target && !snap::flag(entry, "afloat"))
            .cloned()
    }

    /// The one point, as it walks onto it; empty with the bonus gone.
    pub fn aim(&self, seen: &Snapshot) -> Vec<Vec3> {
        let Some(entry) = self.target(seen) else {
            return Vec::new();
        };
        match BonusState::point_of(&entry, &self.layout) {
            Some(at) => vec![at, at],
            None => Vec::new(),
        }
    }

    /// Only one its cold lasts the swim to twice over; none: make for a way out instead.
    #[expect(
        clippy::too_many_arguments,
        reason = "a swimmer's whole sight, as grab's"
    )]
    pub fn swim_for(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        look: i32,
        surfaces: &Surfaces,
        swim_speed: f64,
        tick: i32,
    ) -> Option<(Vec3, i32)> {
        let reach = self.reach.as_ref()?;
        let range = self.profile.bonus_swim_m * self.finding(me);
        let piece = snap::int(me, "piece");
        if range <= 0.0 || snap::ints(seen, "up")[piece as usize] != Up::Deck as i32 {
            return None;
        }

        let cold = snap::double(me, "cold") + self.spare(me);
        let mut best = 0.0;
        let mut chosen: Option<(usize, Vec3)> = None;
        let aboard = aboard(seen);
        for (index, bonus) in aboard.iter().enumerate() {
            let worth = self.worth(bonus.kind);
            if !bonus.afloat || bonus.piece != piece || worth <= 0.0 {
                continue;
            }

            let far = Vec2::new(bonus.pos.x - now_pos.x, bonus.pos.z - now_pos.z).length();
            let opens = bonus.open_to(self.seat, &reach.waits);
            if far > range
                || far / swim_speed * 2.0 >= cold
                || self.opens_long_after(opens, snap::int(seen, "tick"), far / swim_speed)
            {
                continue;
            }

            let score = worth * (1.0 - (self.profile.bonus_walk_share * far / range));
            if score > best {
                best = score;
                chosen = Some((index, bonus.pos));
            }
        }

        let (index, at) = chosen?;
        if snap::int(seen, "tick") <= self.pressed_at {
            return Some((at, 0));
        }

        let mut player = PlayerState::from_dict(me);
        player.pos = now_pos;
        player.facing = InputFrame::yaw_angle(look);
        let by = Grabber {
            player: &player,
            up: Up::Deck as i32,
            height: self.rules.body_height,
            tick,
        };
        if reach.bonus_taken(by, &aboard, surfaces) != index as i32 {
            return Some((at, 0));
        }

        self.pressed_at = tick;
        Some((at, InputFrame::GRAB))
    }

    /// Holding a prop, only a press that takes the bonus: one reaching none lets go of the prop.
    pub fn grab(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        look: i32,
        surfaces: &Surfaces,
        tick: i32,
    ) -> i32 {
        if self.target(seen).is_none() || snap::int(seen, "tick") <= self.pressed_at {
            return 0;
        }

        let aboard = aboard(seen);
        let mut player = PlayerState::from_dict(me);
        player.facing = InputFrame::yaw_angle(look);
        let mut from = vec![now_pos];
        if PropState::held_in(seen, self.seat, Some(&self.holdable)) != -1 {
            from.push(player.pos);
        }

        let reach = self.reach.as_ref().expect("a target only with bonus rules");
        for at in from {
            player.pos = at;
            let height = self.rules.height_at(surfaces, at);
            let by = Grabber {
                player: &player,
                up: Up::Deck as i32,
                height,
                tick,
            };
            // One lying nearer than its own is taken first: holding out for its own, it stood there.
            let takes = reach.bonus_taken(by, &aboard, surfaces);
            if takes == -1 || aboard[takes as usize].id != self.target {
                return 0;
            }
        }

        self.pressed_at = tick;
        InputFrame::GRAB
    }

    /// Seconds of cold Double life adds unspent: a whole meter each (MatchVerdict.ColdLeft).
    pub fn spare(&self, me: &Snapshot) -> f64 {
        let spares = snap::ints(me, "bonuses")
            .iter()
            .filter(|&&kind| self.kinds[kind as usize].spare_meter)
            .count();
        self.rules.cold_meter * spares as f64
    }

    /// A body's radius in from a room's walls, so the sea outside her shell is not room water.
    pub fn floor_held(&self, room_index: i32, at: Vec3, pose: &Arc<ShipPose>) -> f64 {
        if room_index < 0 || room_index as usize >= self.layout.rooms.len() {
            return pose.above_water_held(at);
        }

        let room = &self.layout.rooms[room_index as usize];
        let size = room.area.size;
        let inset = Vec2::new(
            SimMath::min(self.rules.body_radius, size.x * 0.5),
            SimMath::min(self.rules.body_radius, size.y * 0.5),
        );
        let inside = Rect2::new(room.area.position + inset, size - (inset * 2.0));
        let end = inside.end();
        let corners = [
            inside.position,
            Vec2::new(end.x, inside.position.y),
            end,
            Vec2::new(inside.position.x, end.y),
        ];
        let mut lowest = f64::INFINITY;
        for corner in corners {
            let point = Vec3::new(corner.x, room.floor_height, corner.y);
            lowest = SimMath::min(lowest, pose.above_water_held(point));
        }

        lowest
    }

    /// Its room's floor and every room and portal end on the route, bonus_margin_m above water.
    pub fn clear(
        &self,
        graph: &WalkGraph,
        found: &mut WalkSearch,
        zone: i32,
        at: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        let margin = self.profile.bonus_margin_m;
        if self.floor_held(graph.room_of(zone), at, pose) < margin {
            return false;
        }

        for leg in graph.route_in(found, zone) {
            let room = graph.room_of(leg.to_zone);
            if room != WalkGraph::NONE && self.floor_held(room, Vec3::ZERO, pose) < margin {
                return false;
            }

            for end in [leg.entry, leg.exit] {
                if pose.above_water_held(end) < margin {
                    return false;
                }
            }
        }

        true
    }
}
