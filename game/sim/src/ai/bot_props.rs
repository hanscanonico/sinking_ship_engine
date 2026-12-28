//! A bot and her props as its delayed view shows them; nothing here rolls the bot's stream.

use crate::ai::bot_chase::BotChase;
use crate::ai::bot_profile::BotProfile;
use crate::ai::snap;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::faces::Up;
use crate::grab_reach::{GrabReach, Grabber};
use crate::input_frame::InputFrame;
use crate::player_state::{PlayerBody, PlayerState};
use crate::prop_kind::PropKind;
use crate::prop_state::{PropBody, PropState};
use crate::seat_rules::SeatRules;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Grab is pressed only once a press would take the ring, never again till its view shows it.
#[derive(Clone, Debug)]
pub struct BotProps {
    seat: i32,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    bonus_rules: Option<Arc<BonusRules>>,
    /// GrabReach.HoldableOf: all a bot asks of, among the many props.
    holdable: Vec<i32>,
    /// Index in the layout's props; -1 for none.
    pub buoy: i32,
    chase: BotChase,
    pressed_at: i32,
    /// buoy_from of her decks under water and its hands empty, at the last think.
    wanting: bool,
}

impl BotProps {
    pub fn new(
        seat: i32,
        profile: Arc<BotProfile>,
        rules: Arc<BrawlRules>,
        layout: Arc<ShipLayout>,
        bonus_rules: Option<Arc<BonusRules>>,
    ) -> Self {
        let holdable = GrabReach::holdable_of(&layout);
        BotProps {
            seat,
            profile,
            rules,
            layout,
            bonus_rules,
            holdable,
            buoy: -1,
            chase: BotChase::default(),
            pressed_at: -1,
            wanting: false,
        }
    }

    /// Its SeatRules by what it holds and its bonus, as the sim has them as of its view.
    pub fn rules(&self, seen: &Snapshot) -> Arc<SeatRules> {
        Arc::new(SeatRules::in_snapshot(
            seen,
            self.seat,
            &self.layout,
            &self.rules,
            self.bonus_rules.as_ref(),
            Some(&self.holdable),
        ))
    }

    /// Whether it would charge a victim for the prop a charge knocks from its hands.
    pub fn steals_from(&self, seen: &Snapshot, victim: &Snapshot) -> bool {
        if !self.profile.steals
            || !self.wanting
            || PropState::held_in(seen, self.seat, Some(&self.holdable)) != -1
        {
            return false;
        }

        let prop = PropState::held_in(seen, snap::int(victim, "seat"), Some(&self.holdable));
        prop != -1 && self.kind_of(prop).loose_on_charge
    }

    /// `going`: no nearer for a while, it lets that one be, as it does a bonus; score or 0.
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        graph: &WalkGraph,
        (going, under): (bool, f64),
        pose: &Arc<ShipPose>,
    ) -> f64 {
        let now = snap::int(seen, "tick");
        self.chase.remember(now);
        let mut far = self.choose_nearest(seen, me, found, graph, under, pose);
        let after = (self.buoy, far);
        if let Some(until) = self.chase.gives_up(after, going, now, &self.profile) {
            self.chase.let_be(self.buoy, until);
            far = self.choose_nearest(seen, me, found, graph, under, pose);
        }

        if far < f64::INFINITY {
            self.profile.buoy_weight * under
        } else {
            0.0
        }
    }

    /// Never one a body's height nearer the sea than its feet; metres to it, infinite for none.
    fn choose_nearest(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        graph: &WalkGraph,
        under: f64,
        pose: &Arc<ShipPose>,
    ) -> f64 {
        self.buoy = -1;
        self.wanting = under >= self.profile.buoy_from
            && PropState::held_in(seen, self.seat, Some(&self.holdable)) == -1;
        if !self.wanting
            || snap::int(me, "state") != PlayerBody::Grounded as i32
            || found.is_empty()
        {
            return f64::INFINITY;
        }

        let my_pos = snap::vec3(me, "pos");
        let mut lowest = pose.above_water(my_pos) - self.rules.body_height;
        if pose.slope_deg() > self.rules(seen).grip_angle_deg {
            // Down a deck that slides it, one in the water is taken from the sea.
            lowest = SimMath::max(lowest, 0.0);
        }

        let mut nearest = self.profile.buoy_range_m;
        let props = snap::records(seen, "props");
        let surfaces = graph.surfaces();
        for &index in &self.holdable {
            let entry = &props[index as usize];
            if !PropState::within_grasp(Self::body_of(entry)) {
                continue;
            }

            let prop = snap::int(entry, "prop");
            if !self.kind_of(prop).afloat || self.chase.lets_be(prop) {
                continue;
            }

            let stand = self.stand_by(entry);
            if pose.above_water(stand) < lowest {
                continue;
            }

            let on = surfaces
                .borrow()
                .under(stand, self.rules.step_height, Surfaces::NONE);
            let zone = graph.zone_at(stand, on);
            if zone == WalkGraph::NONE {
                continue;
            }

            // Further than the nearest yet, it need not know how far: the search stops there.
            let walked = found.cost_to(zone, nearest);
            if walked == f64::INFINITY {
                continue;
            }

            let far = walked + Vec2::new(stand.x - my_pos.x, stand.z - my_pos.z).length();
            if far <= nearest {
                nearest = far;
                self.buoy = prop;
            }
        }

        if self.buoy != -1 {
            nearest
        } else {
            f64::INFINITY
        }
    }

    /// Where it lies, or for one hung on a span, a body's radius in from it on its deck.
    pub fn stand_by(&self, entry: &Snapshot) -> Vec3 {
        let pos = snap::vec3(entry, "pos");
        if snap::int(entry, "state") != PropBody::Hung as i32 {
            return pos;
        }

        let railing = self.layout.props[snap::int(entry, "prop") as usize].railing;
        let inboard = -self.layout.railing_outward(railing);
        pos + (Vec3::new(inboard.x, 0.0, inboard.y) * self.rules.body_radius)
    }

    /// Where it stands to take the ring, then where that lies; empty with the ring gone.
    pub fn aim(&self, seen: &Snapshot) -> Vec<Vec3> {
        match self.target(seen) {
            None => Vec::new(),
            Some(ring) => vec![self.stand_by(&ring), snap::vec3(&ring, "pos")],
        }
    }

    /// None when gone from where it was, taken by another, or none chosen.
    pub fn target(&self, seen: &Snapshot) -> Option<Arc<Snapshot>> {
        if self.buoy == -1 {
            return None;
        }

        let entry = &snap::records(seen, "props")[self.buoy as usize];
        if PropState::within_grasp(Self::body_of(entry)) {
            Some(Arc::clone(entry))
        } else {
            None
        }
    }

    /// A Grab press if one would take the ring; none while its view predates its last press.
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

        let mut player = PlayerState::from_dict(me);
        player.pos = now_pos;
        player.facing = InputFrame::yaw_angle(look);
        let height = self.rules.height_at(surfaces, now_pos);
        let props = PropState::some_of(seen, &self.holdable);
        let by = Grabber {
            player: &player,
            up: Up::Deck as i32,
            height,
            tick,
        };
        let takes = GrabReach::take(
            by,
            &props,
            &self.layout,
            &self.rules,
            surfaces,
            Some(&self.holdable),
        );
        if takes != self.buoy {
            return 0;
        }

        self.pressed_at = tick;
        InputFrame::GRAB
    }

    pub fn is_solid(&self, prop: i32) -> bool {
        self.kind_of(prop).solid
    }

    fn kind_of(&self, prop: i32) -> Arc<PropKind> {
        self.layout.props[prop as usize]
            .prop_kind()
            .expect("a prop's kind")
    }

    fn body_of(entry: &Snapshot) -> PropBody {
        let state = snap::int(entry, "state");
        PropBody::from_i32(state).unwrap_or_else(|| panic!("a prop's state {state}"))
    }
}
