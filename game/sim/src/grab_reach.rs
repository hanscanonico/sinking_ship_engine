//! What a Grab press does: one question for the sim's grabs and the HUD's prompt alike.

use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::bonus_state::{BonusState, LooseWaits};
use crate::brawl_rules::BrawlRules;
use crate::faces;
use crate::match_state::MatchState;
use crate::player_state::{PlayerAction, PlayerBody, PlayerState};
use crate::prop_state::PropState;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::snapshot_field::{field, SnapValue, Snapshot};
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The match's props, all there, or a snapshot's (PropState::some_of), only the holdable ones.
pub trait PropSlot {
    fn prop(&self) -> Option<&PropState>;
}

impl PropSlot for PropState {
    fn prop(&self) -> Option<&PropState> {
        Some(self)
    }
}

impl PropSlot for Option<PropState> {
    fn prop(&self) -> Option<&PropState> {
        self.as_ref()
    }
}

/// One of these at most; -1 for each it does not do.
#[derive(Clone, Debug)]
pub struct Pressed {
    /// Index among the bonuses lying in the match.
    pub aboard: i32,
    pub let_go: i32,
    pub prop: i32,
}

impl Default for Pressed {
    fn default() -> Self {
        Pressed {
            aboard: -1,
            let_go: -1,
            prop: -1,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Grabber<'a> {
    pub player: &'a PlayerState,
    pub up: i32,
    /// How tall the player is where it stands.
    pub height: f64,
    pub tick: i32,
}

#[derive(Clone, Debug)]
pub struct GrabReach {
    pub ship: Arc<ShipLayout>,
    /// BonusRules.kinds; empty in a match without bonuses.
    pub kinds: Vec<Arc<BonusKind>>,
    rules: Arc<BrawlRules>,
    holdable: Vec<i32>,
    /// ADR 0113.
    pub waits: LooseWaits,
}

impl GrabReach {
    pub fn new(
        layout: Arc<ShipLayout>,
        rules: Arc<BrawlRules>,
        bonus_rules: Option<Arc<BonusRules>>,
    ) -> Self {
        let mut kinds = Vec::new();
        let waits = LooseWaits::of(bonus_rules.as_deref());
        if let Some(bonus_rules) = bonus_rules {
            kinds.extend(bonus_rules.kinds.iter().cloned());
        }

        let holdable = Self::holdable_of(&layout);
        GrabReach {
            ship: layout,
            kinds,
            rules,
            holdable,
            waits,
        }
    }

    /// The nearest bonus first, else letting go of `held` (-1 for none), else the nearest prop.
    pub fn press(
        &self,
        by: Grabber<'_>,
        held: i32,
        aboard: &[BonusState],
        props: &[impl PropSlot],
        surfaces: &Surfaces,
    ) -> Pressed {
        let mut made = Pressed {
            aboard: self.bonus_taken(by, aboard, surfaces),
            ..Pressed::default()
        };
        if made.aboard != -1 {
            return made;
        }

        if held != -1 {
            made.let_go = held;
        } else {
            made.prop = Self::take(
                by,
                props,
                &self.ship,
                &self.rules,
                surfaces,
                Some(&self.holdable),
            );
        }

        made
    }

    /// The HUD's question, answered as the sim answers it.
    pub fn would_press(&self, snapshot: &Snapshot, seat: i32, surfaces: &Surfaces) -> Pressed {
        let Some(SnapValue::Records(seats)) = snapshot.get("seats") else {
            panic!("a snapshot's seats are records");
        };
        let Some(entry) = MatchState::entry_of(seats, seat) else {
            return Pressed::default();
        };
        if matches!(entry.get("out"), Some(SnapValue::Bool(true))) {
            return Pressed::default();
        }

        let mut aboard = Vec::new();
        if let Some(SnapValue::Records(bonuses)) = snapshot.get("bonuses") {
            for bonus in bonuses.iter() {
                aboard.push(BonusState::from_dict(bonus));
            }
        } else {
            panic!("a snapshot's bonuses are records");
        }

        let player = PlayerState::from_dict(&entry);
        let height = self.rules.height_at(surfaces, player.pos);
        let held = PropState::held_in(snapshot, seat, Some(&self.holdable));
        let props = PropState::some_of(snapshot, &self.holdable);
        let up = MatchState::up_of(snapshot, &entry);
        let tick = field(snapshot, "tick").as_i32();
        let by = Grabber {
            player: &player,
            up,
            height,
            tick,
        };
        self.press(by, held, &aboard, &props, surfaces)
    }

    /// PropKind.holdable: a laid saloon's furniture is none of them.
    pub fn holdable_of(layout: &Arc<ShipLayout>) -> Vec<i32> {
        let mut found = Vec::new();
        for (index, prop) in layout.props.iter().enumerate() {
            if prop
                .prop_kind()
                .expect("a prop of a kind there is")
                .holdable
            {
                found.push(index as i32);
            }
        }

        found
    }

    /// Asks only `holdable` when given; -1 for none, as with its hands full.
    pub fn take(
        by: Grabber<'_>,
        props: &[impl PropSlot],
        layout: &Arc<ShipLayout>,
        rules: &Arc<BrawlRules>,
        surfaces: &Surfaces,
        holdable: Option<&[i32]>,
    ) -> i32 {
        let player = by.player;
        if !grabs(player, by.up) {
            return -1;
        }

        let mut best = -1;
        let mut best_gap = f64::INFINITY;
        let all;
        let indices = match holdable {
            Some(holdable) if !holdable.is_empty() => holdable,
            _ => {
                all = Self::holdable_of(layout);
                &all[..]
            }
        };
        for &index in indices {
            let candidate = props[index as usize]
                .prop()
                .expect("a holdable prop asked of");
            if candidate.holder == player.seat {
                return -1;
            }

            if !PropState::within_grasp(candidate.body) {
                continue;
            }

            let prop = &layout.props[candidate.prop as usize];
            let gap = gap(
                by,
                candidate.pos,
                prop.height,
                prop.radius,
                rules,
                surfaces,
                best_gap,
            );
            if gap < best_gap {
                best = candidate.prop;
                best_gap = gap;
            }
        }

        best
    }

    /// Whatever its hands hold, once open to it (ADR 0113); -1 for none. Also a bot's question.
    pub fn bonus_taken(&self, by: Grabber<'_>, aboard: &[BonusState], surfaces: &Surfaces) -> i32 {
        if aboard.is_empty() || !takes_bonus(by.player, by.up) {
            return -1;
        }

        let mut best = -1;
        let mut best_gap = f64::INFINITY;
        for (index, bonus) in aboard.iter().enumerate() {
            let swims = by.player.body == PlayerBody::Swimming;
            if bonus.piece != by.player.piece
                || (swims && !bonus.afloat)
                || by.tick < bonus.open_to(by.player.seat, &self.waits)
            {
                continue;
            }

            let kind = &self.kinds[bonus.kind as usize];
            let at = bonus.point(&self.ship);
            let gap = gap(
                by,
                at,
                kind.height,
                kind.radius,
                &self.rules,
                surfaces,
                best_gap,
            );
            if gap < best_gap {
                best = index as i32;
                best_gap = gap;
            }
        }

        best
    }
}

fn grabs(player: &PlayerState, up: i32) -> bool {
    up == faces::Up::Deck as i32
        && player.body == PlayerBody::Grounded
        && player.action == PlayerAction::Idle
        && !player.is_staggered()
        && !player.is_frozen()
}

/// Swimming takes one afloat, but not while climbing out (ADR 0105).
fn takes_bonus(player: &PlayerState, up: i32) -> bool {
    let body = player.body == PlayerBody::Grounded
        || (player.body == PlayerBody::Swimming && !player.is_climbing());
    up == faces::Up::Deck as i32
        && body
        && player.action == PlayerAction::Idle
        && !player.is_staggered()
        && !player.is_frozen()
}

/// Edge to edge; infinity out of reach or no nearer than `nearest`.
fn gap(
    by: Grabber<'_>,
    at: Vec3,
    tall: f64,
    radius: f64,
    rules: &BrawlRules,
    surfaces: &Surfaces,
    nearest: f64,
) -> f64 {
    let Grabber { player, height, .. } = by;
    let feet = player.pos;
    if at.y + tall < feet.y - rules.step_height || at.y > feet.y + height {
        return f64::INFINITY;
    }

    let offset = Vec2::new(at.x - feet.x, at.z - feet.z);
    let gap = offset.length() - rules.body_radius - radius;
    if gap > rules.grab_reach || gap >= nearest {
        return f64::INFINITY;
    }

    let ahead = Vec2::from_angle(player.facing);
    let touching = rules.grab_touching && gap <= 0.0;
    if !touching
        && !offset.is_zero_approx()
        && SimMath::abs(ahead.angle_to(offset)) > SimMath::deg_to_rad(rules.grab_cone_deg)
    {
        return f64::INFINITY;
    }

    // Seen to its near edge: one against a wall shows that much on this side (ADR 0291).
    let length = offset.length();
    let edge = if length > radius {
        offset * ((length - radius) / length)
    } else {
        Vec2::ZERO
    };
    let near = Vec3::new(feet.x + edge.x, at.y, feet.z + edge.y);
    if surfaces.blocked(feet, near, height, rules.step_height) {
        return f64::INFINITY;
    }

    gap
}
