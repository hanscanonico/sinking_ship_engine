//! A bot and her props (#273) as its delayed view shows them (D10) — every prop seen, walls or
//! not, as the cargo is: what it holds; the lifebuoy it goes for, once buoy_from of her decks
//! are under water and its hands are empty — the nearest it can walk to within buoy_range_m,
//! hung on its span, lying loose or afloat at hand — and the Grab press that takes it once a
//! press would (GrabReach), never a second before its view shows the first; whether, of a
//! profile that steals, it would charge a seat for the ring in its hands, once it would go for
//! one itself; and the rules as they stand for it with what it holds and its bonus (SeatRules)
//! — whether it may brace, how fast its cold drains in the sea, how high it climbs out of it,
//! the slope it holds on. Nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/BotProps.cs`.

use crate::ai::bot_profile::BotProfile;
use crate::ai::snap;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::faces::Up;
use crate::grab_reach::GrabReach;
use crate::input_frame::InputFrame;
use crate::player_state::{PlayerBody, PlayerState};
use crate::prop_kind::PropKind;
use crate::prop_state::{PropBody, PropState};
use crate::seat_rules::SeatRules;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot and her props (#273) as its delayed view shows them (D10) — every prop seen, walls or not, as the cargo is: what it holds; the lifebuoy it goes for, once buoy_from of her decks are under water and its hands are empty — the nearest it can walk to within buoy_range_m, hung on its span, lying loose or afloat at hand — and the Grab press that takes it once a press would (GrabReach), never a second before its view shows the first; whether, of a profile that steals, it would charge a seat for the ring in its hands, once it would go for one itself; and the rules as they stand for it with what it holds and its bonus (SeatRules) — whether it may brace, how fast its cold drains in the sea, how high it climbs out of it, the slope it holds on. Nothing here rolls the bot's stream.
#[derive(Clone, Debug)]
pub struct BotProps {
    seat: i32,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    /// The match's bonus rules (MatchConfig.BonusRules), null for a match without bonuses.
    bonus_rules: Option<Arc<BonusRules>>,
    /// The props a hand may hold (GrabReach.HoldableOf): all a bot asks of, among the many.
    holdable: Vec<i32>,
    /// The lifebuoy it goes for, by its index in the layout's props, as the last think chose it; -1 for none.
    pub buoy: i32,
    /// The tick of its last Grab press, or -1.
    pressed_at: i32,
    /// Whether, at the last think, it would go for a ring: buoy_from of her decks under water and its hands empty.
    wanting: bool,
}

impl BotProps {
    /// The props of a seat's bot in a match on a layout under the rules, played with bonusRules (null for none).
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
            pressed_at: -1,
            wanting: false,
        }
    }

    /// The rules as they stand for it in a snapshot (SeatRules), by what it holds there and its bonus: as the sim has them for its seat as of its view.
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

    /// Whether, its profile stealing and wanting a ring as its last think found it, it would charge a victim — a seat in a snapshot — for the prop in its hands a charge knocks loose.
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

    /// Picks the lifebuoy to go for at a think, from a seat in a snapshot with under of her decks under water under a pose, among those found — a search of the graph from where it stands — reaches, but for any a body's height or more nearer the sea than its own feet: it never goes down a deck toward the water for one. Returns its score, buoy_weight by under, or 0 with none to go for.
    pub fn choose(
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
            return 0.0;
        }

        let my_pos = snap::vec3(me, "pos");
        let lowest = pose.above_water(my_pos) - self.rules.body_height;
        let mut nearest = self.profile.buoy_range_m;
        let props = snap::records(seen, "props");
        let surfaces = graph.surfaces();
        for &index in &self.holdable {
            let entry = &props[index as usize];
            if !PropState::within_grasp(Self::body_of(entry)) {
                continue;
            }

            if !self.kind_of(snap::int(entry, "prop")).afloat {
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
                self.buoy = snap::int(entry, "prop");
            }
        }

        if self.buoy != -1 {
            self.profile.buoy_weight * under
        } else {
            0.0
        }
    }

    /// Where a body stands to take the prop an entry — a prop of a snapshot — describes: where it lies, or for one hung on a span, a body's radius in from it on its deck.
    pub fn stand_by(&self, entry: &Snapshot) -> Vec3 {
        let pos = snap::vec3(entry, "pos");
        if snap::int(entry, "state") != PropBody::Hung as i32 {
            return pos;
        }

        let railing = self.layout.props[snap::int(entry, "prop") as usize].railing;
        let inboard = -self.layout.railing_outward(railing);
        pos + (Vec3::new(inboard.x, 0.0, inboard.y) * self.rules.body_radius)
    }

    /// Where it stands to take the lifebuoy it goes for (StandBy), then where that lies, as a snapshot has it; empty, the ring gone (Target).
    pub fn aim(&self, seen: &Snapshot) -> Vec<Vec3> {
        match self.target(seen) {
            None => Vec::new(),
            Some(ring) => vec![self.stand_by(&ring), snap::vec3(&ring, "pos")],
        }
    }

    /// The prop a snapshot has as the lifebuoy it goes for, or none: gone from where it was, taken by another, or none chosen.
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

    /// A Grab press on a tick when a press by the bot — a seat in a snapshot, carried to a point and looking a yaw — would take the lifebuoy it goes for, as the surfaces have her; else nothing. None while its view predates its last.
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
        let takes = GrabReach::take(
            &player,
            Up::Deck as i32,
            height,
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

    /// The kind of a prop of the layout's.
    fn kind_of(&self, prop: i32) -> Arc<PropKind> {
        self.layout.props[prop as usize]
            .prop_kind()
            .expect("a prop's kind")
    }

    /// A prop entry's state, as the C#'s `(PropState.PropBody)(int)entry["state"]`.
    fn body_of(entry: &Snapshot) -> PropBody {
        let state = snap::int(entry, "state");
        PropBody::from_i32(state).unwrap_or_else(|| panic!("a prop's state {state}"))
    }
}
