//! A bot and the bonuses aboard (#307) as its delayed view shows them (D10) — every one, walls
//! or not, as the props are: the feed has told every player each one's kind and room. The bonus
//! it goes for, chosen at a think: of a kind worth something to it — each it takes adds to
//! those it has, one more of a kind it has worth as much less as it gives less
//! (BonusKind.NextShare) — a walk of its range or less away — bonus_range_m, grown on a hull
//! longer than the steamer's (BotProfile.BonusRange) — while the floor it lies on and the
//! lowest point of its way there stand bonus_margin_m or more above the water as its view has
//! the water now — never as the timeline has it next; the best for its worth, less the farther
//! it lies. Unlike a lifebuoy, it goes down toward the water for one by design. Then the Grab
//! press that takes it once a press would (GrabReach), never a second before its view shows the
//! first. And the spare cold meters its own bonuses give it, unspent (Double life): more time
//! in the sea, which its swim counts on. Nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/BotBonuses.cs`.

use crate::ai::bot_profile::BotProfile;
use crate::ai::snap;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::bonus_state::BonusState;
use crate::brawl_rules::BrawlRules;
use crate::faces::Up;
use crate::grab_reach::GrabReach;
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

/// A bot and the bonuses aboard (#307) as its delayed view shows them (D10) — every one, walls or not, as the props are: the feed has told every player each one's kind and room. The bonus it goes for, chosen at a think: of a kind worth something to it — each it takes adds to those it has, one more of a kind it has worth as much less as it gives less (BonusKind.NextShare) — a walk of its range or less away — bonus_range_m, grown on a hull longer than the steamer's (BotProfile.BonusRange) — while the floor it lies on and the lowest point of its way there stand bonus_margin_m or more above the water as its view has the water now — never as the timeline has it next; the best for its worth, less the farther it lies. Unlike a lifebuoy, it goes down toward the water for one by design. Then the Grab press that takes it once a press would (GrabReach), never a second before its view shows the first. And the spare cold meters its own bonuses give it, unspent (Double life): more time in the sea, which its swim counts on. Nothing here rolls the bot's stream.
#[derive(Clone, Debug)]
pub struct BotBonuses {
    /// The bonus spot of the bonus it goes for, by its index in the layout's, as the last think chose it; -1 for none.
    pub spot: i32,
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
            spot: -1,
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

    /// Picks the bonus to go for at a think, from a seat in a snapshot, among those found — a search of the graph from where it stands — reaches under a pose: of a kind worth something to it (Worth), less for each of the kind it has (BonusKind.NextShare), a walk of its range or less away, its floor and its way there its margin above the water (Clear) — the best by its worth, less by up to bonus_walk_share of that the farther away it lies. Returns its score, that by bonus_weight, or 0 with none to go for: none, too, off her decks, where a body takes nothing (GrabReach) and her spots are no points of the frame it finds its way in.
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        graph: &WalkGraph,
        pose: &Arc<ShipPose>,
    ) -> f64 {
        self.spot = -1;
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
        let held = snap::ints(me, "bonuses");
        let surfaces = graph.surfaces();
        let mut best = 0.0;
        for entry in snap::records(seen, "bonuses").iter() {
            let kind = snap::int(entry, "kind");
            let has = held.iter().filter(|&&mine| mine == kind).count() as i32;
            let gain = self.worth(kind) * self.kinds[kind as usize].next_share(has);
            let at = self.layout.bonus_spots[snap::int(entry, "spot") as usize].point;
            let on = surfaces
                .borrow()
                .under(at, self.rules.step_height, Surfaces::NONE);
            let zone = graph.zone_at(at, on);
            if gain <= 0.0 || zone == WalkGraph::NONE {
                continue;
            }

            // Past its range, it need not know how far: the search stops there.
            let walked = found.cost_to(zone, self.range);
            if walked == f64::INFINITY {
                continue;
            }

            let far = walked + Vec2::new(at.x - my_pos.x, at.z - my_pos.z).length();
            if far > self.range || !self.clear(graph, found, zone, at, pose) {
                continue;
            }

            let walk = self.profile.bonus_walk_share * far / self.range;
            let score = self.profile.bonus_weight * gain * (1.0 - walk);
            if score > best {
                best = score;
                self.spot = snap::int(entry, "spot");
            }
        }

        best
    }

    /// What a bonus of a kind — by its index among the match's bonus kinds, -1 for none — is worth to the bot: its tier's worth for the kind (BotProfile.WorthOf), nothing for one it leaves out.
    pub fn worth(&self, kind: i32) -> f64 {
        if kind == -1 {
            return 0.0;
        }

        self.profile.worth_of(&self.kinds[kind as usize])
    }

    /// The bonus a snapshot has aboard at the spot it goes for, or none: taken, lost, or none chosen.
    pub fn target(&self, seen: &Snapshot) -> Option<Arc<Snapshot>> {
        if self.spot == -1 {
            return None;
        }

        snap::records(seen, "bonuses")
            .iter()
            .find(|entry| snap::int(entry, "spot") == self.spot)
            .cloned()
    }

    /// Where it stands to take the bonus it goes for and where that lies, as a snapshot has it — the one spot: it walks onto it — or empty, the bonus gone.
    pub fn aim(&self, seen: &Snapshot) -> Vec<Vec3> {
        if self.target(seen).is_none() {
            return Vec::new();
        }

        let at = self.layout.bonus_spots[self.spot as usize].point;
        vec![at, at]
    }

    /// A Grab press on a tick when a press by the bot — a seat in a snapshot, carried to a point and looking a yaw — would take the bonus it goes for, as the surfaces have her; else nothing. None while its view predates its last. A press that reaches no bonus lets go of what the hands hold: holding a prop, it presses only once a press would take the bonus from where its view shows it, too.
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
            let takes = reach.bonus_taken(&player, Up::Deck as i32, height, &aboard, surfaces);
            if takes == -1 || aboard[takes as usize].spot != self.spot {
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

    /// How high above the water there is in her now under a pose the floor under a body at a point in the layout's room of an index — None on an open deck — stands (ShipPose.AboveWaterHeld): a room's by its lowest corner, where the water comes in first, an open deck's where the body stands. A dry room on dry cells stands clear of any water, however far below the sea outside her it lies (#340); a room with water in it, or in a cell under it, as far as its floor is over that. A room's corners are where a body's middle can come to, a body's radius in from the middle of its walls its area runs out to: at her shell that middle lies past her cells, where the sea outside her would read as water in the room (#491).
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
