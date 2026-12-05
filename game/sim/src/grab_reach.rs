//! What a Grab press does (#273, #307), in a match on one layout under its rules: one question,
//! which the sim's grabs and the HUD's prompt both ask (D13), so the prompt names what a press
//! would do. A press takes the nearest bonus aboard it reaches, whatever its hands hold; else,
//! holding a prop, it lets go of it; else it takes the nearest prop that can be held — loose on
//! a deck, afloat at hand or hung on a railing. It reaches a thing within grab_reach beyond the
//! body's edge and the thing's, inside grab_cone_deg of where the body faces, at a height it
//! reaches — from step_height under its feet up to its own height, a ring on a railing among
//! them — with no blocker between them; of two as near, the first: the lower prop, the bonus
//! aboard first — whatever bonuses the body has: it takes any number, of any kind. Only a body
//! on its feet on her decks, idle, neither staggered nor frozen, takes anything.
//!
//! Ported from the C# `GrabReach.cs`.

use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::bonus_state::BonusState;
use crate::brawl_rules::BrawlRules;
use crate::faces;
use crate::match_state::MatchState;
use crate::player_state::{PlayerAction, PlayerBody, PlayerState};
use crate::prop_state::PropState;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::snapshot_field::{SnapValue, Snapshot};
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// An entry of the props a press reads (C#'s `IReadOnlyList<PropState?>`): the match's own,
/// every one there, or a snapshot's (PropState.SomeOf), only the holdable ones there.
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

/// What one Grab press does (Press): one of these at most; -1 for each it does not do.
#[derive(Clone, Debug)]
pub struct Pressed {
    /// The bonus aboard it takes, by its place among the bonuses aboard.
    pub aboard: i32,
    /// The prop it lets go of, the one in its hands, by its index in the layout's props.
    pub let_go: i32,
    /// The prop it takes, by its index in the layout's props.
    pub prop: i32,
}

impl Default for Pressed {
    /// The C# field initializers: a press that does nothing.
    fn default() -> Self {
        Pressed {
            aboard: -1,
            let_go: -1,
            prop: -1,
        }
    }
}

/// What a Grab press does (#273, #307), in a match on one layout under its rules: one question, which the sim's grabs and the HUD's prompt both ask (D13), so the prompt names what a press would do. A press takes the nearest bonus aboard it reaches, whatever its hands hold; else, holding a prop, it lets go of it; else it takes the nearest prop that can be held — loose on a deck, afloat at hand or hung on a railing. It reaches a thing within grab_reach beyond the body's edge and the thing's, inside grab_cone_deg of where the body faces, at a height it reaches — from step_height under its feet up to its own height, a ring on a railing among them — with no blocker between them; of two as near, the first: the lower prop, the bonus aboard first — whatever bonuses the body has: it takes any number, of any kind. Only a body on its feet on her decks, idle, neither staggered nor frozen, takes anything.
#[derive(Clone, Debug)]
pub struct GrabReach {
    /// The ship it reaches over, and the kinds of the match's bonuses (BonusRules.Kinds) — none in a match without bonuses: read them, never write them.
    pub ship: Arc<ShipLayout>,
    pub kinds: Vec<Arc<BonusKind>>,
    rules: Arc<BrawlRules>,
    /// The props a hand may hold (HoldableOf).
    holdable: Vec<i32>,
}

impl GrabReach {
    /// The reach of a match on a layout under rules, played with bonus rules (null for none).
    /// C# defaults: bonusRules = null.
    pub fn new(
        layout: Arc<ShipLayout>,
        rules: Arc<BrawlRules>,
        bonus_rules: Option<Arc<BonusRules>>,
    ) -> Self {
        let mut kinds = Vec::new();
        if let Some(bonus_rules) = bonus_rules {
            kinds.extend(bonus_rules.kinds.iter().cloned());
        }

        let holdable = Self::holdable_of(&layout);
        GrabReach {
            ship: layout,
            kinds,
            rules,
            holdable,
        }
    }

    /// What a Grab press by a player does now — it so tall where it stands, in the frame up, its hands holding the prop held (-1 for none) — with the bonuses aboard and props as the match has them, and her as surfaces has her.
    pub fn press(
        &self,
        player: &PlayerState,
        up: i32,
        height: f64,
        held: i32,
        aboard: &[BonusState],
        props: &[impl PropSlot],
        surfaces: &Surfaces,
    ) -> Pressed {
        let mut made = Pressed {
            aboard: self.bonus_taken(player, up, height, aboard, surfaces),
            ..Pressed::default()
        };
        if made.aboard != -1 {
            return made;
        }

        if held != -1 {
            made.let_go = held;
        } else {
            made.prop = Self::take(
                player,
                up,
                height,
                props,
                &self.ship,
                &self.rules,
                surfaces,
                Some(&self.holdable),
            );
        }

        made
    }

    /// What a Grab press by a seat would do as a snapshot stands, her as surfaces has her then: the HUD's question, answered as the sim answers it.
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
        self.press(&player, up, height, held, &aboard, &props, surfaces)
    }

    /// The props of a layout a Grab press may take (PropKind.Holdable), by index in order: the only ones a hand ever holds — a laid saloon's furniture none of them.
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

    /// The prop a player — so tall where it stands, in the frame up — would take with a Grab press now, by its index in the layout's props, as props has them — only holdable's (HoldableOf) asked of, or of none given every one; -1 for none, as with its hands full. What a press does with no bonus in reach and nothing held (Press), and what a bot asks of the ring it goes for.
    /// C# defaults: holdable = null.
    pub fn take(
        player: &PlayerState,
        up: i32,
        height: f64,
        props: &[impl PropSlot],
        layout: &Arc<ShipLayout>,
        rules: &Arc<BrawlRules>,
        surfaces: &Surfaces,
        holdable: Option<&[i32]>,
    ) -> i32 {
        if !grabs(player, up) {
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
                player,
                height,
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

    /// The bonus of aboard — its place among them — a Grab press by a player takes, whatever its hands hold and whatever bonuses it has, as Take() reaches a prop; -1 for none. What a press does first (Press), and what a bot asks of the bonus it goes for.
    pub fn bonus_taken(
        &self,
        player: &PlayerState,
        up: i32,
        height: f64,
        aboard: &[BonusState],
        surfaces: &Surfaces,
    ) -> i32 {
        if aboard.is_empty() || !grabs(player, up) {
            return -1;
        }

        let mut best = -1;
        let mut best_gap = f64::INFINITY;
        for (index, bonus) in aboard.iter().enumerate() {
            let kind = &self.kinds[bonus.kind as usize];
            let at = self.ship.bonus_spots[bonus.spot as usize].point;
            let gap = gap(
                player,
                height,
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

/// Whether a player takes anything with a press: on its feet on her decks, idle, neither staggered nor frozen.
fn grabs(player: &PlayerState, up: i32) -> bool {
    up == faces::Up::Deck as i32
        && player.body == PlayerBody::Grounded
        && player.action == PlayerAction::Idle
        && !player.is_staggered()
        && !player.is_frozen()
}

/// How far beyond the body's edge and a thing's — standing at a point, so tall, of a radius — a player so tall reaches for it; infinity where it does not, or no nearer than nearest.
#[allow(clippy::too_many_arguments)]
fn gap(
    player: &PlayerState,
    height: f64,
    at: Vec3,
    tall: f64,
    radius: f64,
    rules: &BrawlRules,
    surfaces: &Surfaces,
    nearest: f64,
) -> f64 {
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
    if !offset.is_zero_approx()
        && SimMath::abs(ahead.angle_to(offset)) > SimMath::deg_to_rad(rules.grab_cone_deg)
    {
        return f64::INFINITY;
    }

    if surfaces.blocked(feet, at, height, rules.step_height) {
        return f64::INFINITY;
    }

    gap
}
