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
//! Ported from the C# `GrabReach.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::bonus_state::BonusState;
use crate::brawl_rules::BrawlRules;
use crate::player_state::PlayerState;
use crate::prop_state::PropState;
use crate::ship_layout::ShipLayout;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use std::sync::Arc;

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
        todo!()
    }

    /// What a Grab press by a player does now — it so tall where it stands, in the frame up, its hands holding the prop held (-1 for none) — with the bonuses aboard and props as the match has them, and her as surfaces has her.
    pub fn press(
        &self,
        player: &PlayerState,
        up: i32,
        height: f64,
        held: i32,
        aboard: &[BonusState],
        props: &[Option<PropState>],
        surfaces: &Surfaces,
    ) -> Pressed {
        todo!()
    }

    /// What a Grab press by a seat would do as a snapshot stands, her as surfaces has her then: the HUD's question, answered as the sim answers it.
    pub fn would_press(&self, snapshot: &Snapshot, seat: i32, surfaces: &Surfaces) -> Pressed {
        todo!()
    }

    /// The props of a layout a Grab press may take (PropKind.Holdable), by index in order: the only ones a hand ever holds — a laid saloon's furniture none of them.
    pub fn holdable_of(layout: &Arc<ShipLayout>) -> Vec<i32> {
        todo!()
    }

    /// The prop a player — so tall where it stands, in the frame up — would take with a Grab press now, by its index in the layout's props, as props has them — only holdable's (HoldableOf) asked of, or of none given every one; -1 for none, as with its hands full. What a press does with no bonus in reach and nothing held (Press), and what a bot asks of the ring it goes for.
    /// C# defaults: holdable = null.
    pub fn take(
        player: &PlayerState,
        up: i32,
        height: f64,
        props: &[Option<PropState>],
        layout: &Arc<ShipLayout>,
        rules: &Arc<BrawlRules>,
        surfaces: &Surfaces,
        holdable: Option<&[i32]>,
    ) -> i32 {
        todo!()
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
        todo!()
    }
}
