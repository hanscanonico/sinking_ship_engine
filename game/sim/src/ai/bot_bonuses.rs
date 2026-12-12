//! A bot and the bonuses as its delayed view shows them: the one it goes for on her decks, at a
//! spot or loose, the one it swims for afloat, the Grab press that takes it, and the spare cold
//! meters its own bonuses give it. Nothing here rolls the bot's stream.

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
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot's bonuses: it goes for one worth something to it, within its range, whose floor and way
/// there stand bonus_margin_m above the water as its view has it now, never as the timeline will.
/// Unlike a lifebuoy, it goes down toward the water for one by design.
#[derive(Clone, Debug)]
pub struct BotBonuses {
    /// The bonus it goes for on her decks, by its id (BonusState.id), as the last think chose it; -1 for none.
    pub target: i32,
    seat: i32,
    profile: Arc<BotProfile>,
    /// How far a walk it goes for a bonus on her hull (BotProfile.BonusRange).
    range: f64,
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    /// What a Grab press reaches, in a match played with bonuses; null in one without.
    reach: Option<GrabReach>,
    /// The kinds of the match's bonuses (BonusRules.Kinds): none in a match without bonuses.
    kinds: Vec<Arc<BonusKind>>,
    /// The props a hand may hold (GrabReach.HoldableOf).
    holdable: Vec<i32>,
    /// The tick of its last Grab press, or -1.
    pressed_at: i32,
}

impl BotBonuses {
    /// The bonuses of a seat's bot in a match on a layout under the rules, played with bonusRules (null for none).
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
        }
    }

    /// Picks the bonus to go for at a think among those `found` reaches: worth something to it, in
    /// range, its floor and way clear of the water, the best by worth less the farther it lies. Its
    /// score by bonus_weight, or 0 with none (always off her decks, where nothing is taken).
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        graph: &WalkGraph,
        pose: &Arc<ShipPose>,
    ) -> f64 {
        self.target = -1;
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

            // Every copy gives the whole of what one gives (ADR 0104): one more is worth as
            // much as the first.
            let gain = self.worth(snap::int(entry, "kind"));
            let Some(at) = BonusState::point_of(entry, &self.layout) else {
                continue;
            };
            let on = surfaces
                .borrow()
                .under(at, self.rules.step_height, Surfaces::NONE);
            let zone = graph.zone_at(at, on);
            if gain <= 0.0 || zone == WalkGraph::NONE {
                continue;
            }

            // Past its range, it need not know how far: the search stops there.
            let walked = found.cost_to(zone, range);
            if walked == f64::INFINITY {
                continue;
            }

            let far = walked + Vec2::new(at.x - my_pos.x, at.z - my_pos.z).length();
            if far > range || !self.clear(graph, found, zone, at, pose) {
                continue;
            }

            let walk = self.profile.bonus_walk_share * far / range;
            let score = self.profile.bonus_weight * gain * (1.0 - walk);
            if score > best {
                best = score;
                self.target = snap::int(entry, "id");
            }
        }

        best
    }

    /// How much farther than its own range it looks for bonuses, by the Finders it holds
    /// (BotProfile.finding, ADR 0111).
    pub fn finding(&self, me: &Snapshot) -> f64 {
        let finds: i32 = snap::ints(me, "bonuses")
            .iter()
            .map(|&kind| self.kinds[kind as usize].finds)
            .sum();
        self.profile.finding(finds)
    }

    /// What a bonus of a kind — by its index among the match's bonus kinds, -1 for none — is worth to the bot: its tier's worth for the kind (BotProfile.WorthOf), nothing for one it leaves out.
    pub fn worth(&self, kind: i32) -> f64 {
        if kind == -1 {
            return 0.0;
        }

        self.profile.worth_of(&self.kinds[kind as usize])
    }

    /// Whether the last think chose a bonus to go for.
    pub fn goes(&self) -> bool {
        self.target != -1
    }

    /// The bonus a snapshot has lying on her decks that it goes for, or none: taken, lost, afloat
    /// or none chosen.
    pub fn target(&self, seen: &Snapshot) -> Option<Arc<Snapshot>> {
        if self.target == -1 {
            return None;
        }

        snap::records(seen, "bonuses")
            .iter()
            .find(|entry| snap::int(entry, "id") == self.target && !snap::flag(entry, "afloat"))
            .cloned()
    }

    /// Where it stands to take the bonus it goes for and where that lies, as a snapshot has it — the one point: it walks onto it — or empty, the bonus gone.
    pub fn aim(&self, seen: &Snapshot) -> Vec<Vec3> {
        let Some(entry) = self.target(seen) else {
            return Vec::new();
        };
        match BonusState::point_of(&entry, &self.layout) {
            Some(at) => vec![at, at],
            None => Vec::new(),
        }
    }

    /// In the sea: the bonus afloat on its piece worth the most to it within bonus_swim_m, less
    /// the farther it lies, that its cold lasts the swim to twice over — where it lies and the
    /// Grab press that takes it now, or 0 — or none, to make for a way out instead.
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
        let aboard: Vec<BonusState> = snap::records(seen, "bonuses")
            .iter()
            .map(|entry| BonusState::from_dict(entry))
            .collect();
        for (index, bonus) in aboard.iter().enumerate() {
            let worth = self.worth(bonus.kind);
            if !bonus.afloat || bonus.piece != piece || worth <= 0.0 {
                continue;
            }

            let far = Vec2::new(bonus.pos.x - now_pos.x, bonus.pos.z - now_pos.z).length();
            if far > range || far / swim_speed * 2.0 >= cold {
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
        };
        if reach.bonus_taken(by, &aboard, surfaces) != index as i32 {
            return Some((at, 0));
        }

        self.pressed_at = tick;
        Some((at, InputFrame::GRAB))
    }

    /// A Grab press on a tick when a press would take the bonus it goes for; None while its view
    /// predates its last press. Holding a prop, it presses only once a press would take the bonus,
    /// as a press that reaches none lets go of what the hands hold.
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

        let aboard: Vec<BonusState> = snap::records(seen, "bonuses")
            .iter()
            .map(|entry| BonusState::from_dict(entry))
            .collect();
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
            };
            let takes = reach.bonus_taken(by, &aboard, surfaces);
            if takes == -1 || aboard[takes as usize].id != self.target {
                return 0;
            }
        }

        self.pressed_at = tick;
        InputFrame::GRAB
    }

    /// The seconds of cold the spare meters a seat's bonuses give it add while unspent (Double life): a whole cold meter more each, as the sim counts them (MatchVerdict.ColdLeft); none without one.
    pub fn spare(&self, me: &Snapshot) -> f64 {
        let spares = snap::ints(me, "bonuses")
            .iter()
            .filter(|&&kind| self.kinds[kind as usize].spare_meter)
            .count();
        self.rules.cold_meter * spares as f64
    }

    /// How far above the water in her the floor under a body stands (ShipPose.AboveWaterHeld): a
    /// room's at its lowest corner, a body's radius in from its walls so the sea outside her shell
    /// is not read as room water; an open deck's (negative `room_index`) at `at`.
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

    /// Whether the way to a bonus in a zone stays above the water by the bonus margin: its room's floor, and every room and portal end along the route to it.
    fn clear(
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
