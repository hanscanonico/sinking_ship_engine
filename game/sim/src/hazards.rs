//! The hazards with state (SH10, §6): the ship's loose cargo, and the damage its railings take.
//! Rules, never physics bodies (D1); their state is MatchState's and in the snapshot (D5). A
//! crate is an upright circle on the deck, as a body is (D8). It holds while the deck is no
//! steeper than its own grip angle; past it, the world's gravity turned by the pose pulls it
//! downhill against its friction — the slope rule bodies follow. It meets walls, blockers,
//! railings and the other crates through Surfaces (D6), and falls off an open edge or down a
//! stair opening. Falling into the sea, it is lost once the water stands crate_lift_depth over
//! its underside; standing, the water lifts it off its floor there, and it floats on its cell's
//! water crate_draft deep, never under its floor, rising with it — a blocker still, as it
//! stood, and its lid a surface a body may stand on, carried by nothing — until its top meets
//! the ceiling over it or, with none, until the water over its floor is crate_adrift_depth deep
//! and the sea sweeps it away: lost. As she heels and trims her water runs to her low side and
//! carries it there, whatever its height in her: crate_float_pull of the deck-plane pull of
//! gravity, with no grip angle to hold it and none on an even keel, into her walls, blockers
//! and the other crates as a sliding crate meets them — and off an open edge or through a
//! broken span into the sea, lost. Its planar speed keeps crate_float_drag of itself a tick,
//! against a standing crate's friction — of itself over the water's, where the water moves
//! (Currents, #616): afloat, it drifts with the current. The water falling back under
//! crate_lift_depth over its floor sets it down there again. Running into a brawler at
//! crate_impact_speed or more, it staggers it and knocks it back through a hit-stop, as a shove
//! does (D12), and keeps going, slowed; slower, it pushes it. Either way the two part with the
//! closing speed by their masses. A shove sends a crate at its knockback weighed by the two
//! masses, never faster than the shove's own. Two crates meeting part the same way, by their
//! masses — with crate_restitution of the speed they met at from crate_impact_speed, together
//! below it — the one running into the other handing on its shover; and a staggered body
//! slamming into a crate at crate_impact_speed or more sends it off so (Slams). A body on its
//! feet leans on a crate as on a wall: a laden crate does not give to a walk. Furniture is a
//! crate of a kind of its own (PropKind): its own draft is both the water that lifts it and how
//! deep it rides — a table stands in the water until it nearly covers its top; floating aboard,
//! it comes down afloat as it falls into the water and rides pressed under the ceiling, lost
//! only to the open sea; a body moving into a piece that gives way pushes it before it (Gives);
//! a harmless piece only ever pushes a body it runs into, and damages no railing. Every prop of
//! hers is stepped as a crate is (#273) while it lies loose — not hung on a railing nor held —
//! but only a solid one (PropKind) holds bodies back, stands a lid, takes a shove, runs into a
//! body or damages a railing: bodies walk through any other. A prop hung on a span the sinking
//! fails, the match breaks or a collapse takes is lost with it. A crate at rest — standing
//! still on her own floor, clear of everything, since the last tick it was stepped — is passed
//! over, as stepping it would leave it as it is, until anything runs into it, the deck tilts
//! past its grip, the water reaches it, her shape changes (Surfaces.Shapes) or a door's leaf
//! slides by it (DoorLeaves): a saloon of furniture costs a tick only what moves in it, however
//! her doors shut elsewhere. What rests is never the match's state: stepped, it would come out
//! the same. A vault damages the span it goes over by vault_damage, and a crate crossing one at
//! railing_break_speed or more by crate_damage; a span with no hits left is broken, gone from
//! Surfaces like a failed one, and holds nothing. A funnel falling (SH31) knocks down every
//! body in the strip it lands across on the tick it lands (FunnelFall, from the pose): sent out
//! of it to the side its centre is on at struck_knockback, staggered struck_stagger and held
//! through a hit-stop, as a crate's impact is (D12) — no brace takes anything off it. What it
//! lands on and the railings it breaks are the pose's (SinkSchedule.PlaceFalls). MatchSim steps
//! the crates once a tick, after the bodies have moved, landed and thawed and before the shoves
//! (§4); a funnel lands first. Once she has broken (SH33) there are hazards per piece of her
//! (Pieces): each the crates over its stretch, the bodies on it and its railings, numbered
//! among its own — a span's hits are hers. The Godot game hands its contact passes and its rest
//! test to its extension where that is loaded; the GDScript they replace is the one path here.
//!
//! Ported from the C# `Hazards.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::brawl_rules::BrawlRules;
use crate::currents::Currents;
use crate::match_config::MatchConfig;
use crate::match_state::MatchState;
use crate::pieces::Pieces;
use crate::player_state::PlayerState;
use crate::prop_kind::PropKind;
use crate::prop_stands::PropStands;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::ship_prop::ShipProp;
use crate::shove_resolver;
use crate::sim_event::SimEvent;
use crate::sinking::cell_map::CellMap;
use crate::surfaces;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use std::sync::Arc;

/// How a tick takes a crate: none of its loose ones aboard, or at rest, or stepped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Turn {
    #[default]
    None = 0,
    Rests = 1,
    Steps = 2,
}

impl Turn {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 3;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Turn> {
        match value {
            0 => Some(Turn::None),
            1 => Some(Turn::Rests),
            2 => Some(Turn::Steps),
            _ => None,
        }
    }
}

/// The hazards with state (SH10, §6): the ship's loose cargo, and the damage its railings take. Rules, never physics bodies (D1); their state is MatchState's and in the snapshot (D5). A crate is an upright circle on the deck, as a body is (D8). It holds while the deck is no steeper than its own grip angle; past it, the world's gravity turned by the pose pulls it downhill against its friction — the slope rule bodies follow. It meets walls, blockers, railings and the other crates through Surfaces (D6), and falls off an open edge or down a stair opening. Falling into the sea, it is lost once the water stands crate_lift_depth over its underside; standing, the water lifts it off its floor there, and it floats on its cell's water crate_draft deep, never under its floor, rising with it — a blocker still, as it stood, and its lid a surface a body may stand on, carried by nothing — until its top meets the ceiling over it or, with none, until the water over its floor is crate_adrift_depth deep and the sea sweeps it away: lost. As she heels and trims her water runs to her low side and carries it there, whatever its height in her: crate_float_pull of the deck-plane pull of gravity, with no grip angle to hold it and none on an even keel, into her walls, blockers and the other crates as a sliding crate meets them — and off an open edge or through a broken span into the sea, lost. Its planar speed keeps crate_float_drag of itself a tick, against a standing crate's friction — of itself over the water's, where the water moves (Currents, #616): afloat, it drifts with the current. The water falling back under crate_lift_depth over its floor sets it down there again. Running into a brawler at crate_impact_speed or more, it staggers it and knocks it back through a hit-stop, as a shove does (D12), and keeps going, slowed; slower, it pushes it. Either way the two part with the closing speed by their masses. A shove sends a crate at its knockback weighed by the two masses, never faster than the shove's own. Two crates meeting part the same way, by their masses — with crate_restitution of the speed they met at from crate_impact_speed, together below it — the one running into the other handing on its shover; and a staggered body slamming into a crate at crate_impact_speed or more sends it off so (Slams). A body on its feet leans on a crate as on a wall: a laden crate does not give to a walk. Furniture is a crate of a kind of its own (PropKind): its own draft is both the water that lifts it and how deep it rides — a table stands in the water until it nearly covers its top; floating aboard, it comes down afloat as it falls into the water and rides pressed under the ceiling, lost only to the open sea; a body moving into a piece that gives way pushes it before it (Gives); a harmless piece only ever pushes a body it runs into, and damages no railing. Every prop of hers is stepped as a crate is (#273) while it lies loose — not hung on a railing nor held — but only a solid one (PropKind) holds bodies back, stands a lid, takes a shove, runs into a body or damages a railing: bodies walk through any other. A prop hung on a span the sinking fails, the match breaks or a collapse takes is lost with it. A crate at rest — standing still on her own floor, clear of everything, since the last tick it was stepped — is passed over, as stepping it would leave it as it is, until anything runs into it, the deck tilts past its grip, the water reaches it, her shape changes (Surfaces.Shapes) or a door's leaf slides by it (DoorLeaves): a saloon of furniture costs a tick only what moves in it, however her doors shut elsewhere. What rests is never the match's state: stepped, it would come out the same. A vault damages the span it goes over by vault_damage, and a crate crossing one at railing_break_speed or more by crate_damage; a span with no hits left is broken, gone from Surfaces like a failed one, and holds nothing. A funnel falling (SH31) knocks down every body in the strip it lands across on the tick it lands (FunnelFall, from the pose): sent out of it to the side its centre is on at struck_knockback, staggered struck_stagger and held through a hit-stop, as a crate's impact is (D12) — no brace takes anything off it. What it lands on and the railings it breaks are the pose's (SinkSchedule.PlaceFalls). MatchSim steps the crates once a tick, after the bodies have moved, landed and thawed and before the shoves (§4); a funnel lands first. Once she has broken (SH33) there are hazards per piece of her (Pieces): each the crates over its stretch, the bodies on it and its railings, numbered among its own — a span's hits are hers. The Godot game hands its contact passes and its rest test to its extension where that is loaded; the GDScript they replace is the one path here.
pub struct Hazards {
    /// For tests: every crate stepped every tick, none passed over at rest — what proves that passing over changes nothing. One hazards' own here, where the Godot game keeps one switch for all of them: the sim has no static state, and a match hands its own to each piece's hazards (MatchSim.NeverRest).
    pub never_rest: bool,
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    props: Vec<ShipProp>,
    /// Per prop, its kind; 1 for a solid one; its grip angle; and how deep the water lifts it (PropKind.Lift).
    kinds: Vec<Arc<PropKind>>,
    solid: Vec<u8>,
    grips: Vec<f64>,
    lifts: Vec<f64>,
    surfaces: Shared<Surfaces>,
    /// The piece of her these are, and her pieces; null for a ship that never breaks.
    piece: i32,
    pieces: Option<Shared<Pieces>>,
    /// The currents of the piece that drift its props afloat (Currents), or null for none.
    currents: Option<Shared<Currents>>,
    /// Per crate, 1 while it is over this piece's stretch, as of this tick's step.
    aboard: Vec<u8>,
    stagger_ticks: i32,
    hitstop_ticks: i32,
    hitstop_braced_ticks: i32,
    credit_window_ticks: i32,
    struck_ticks: i32,
    /// The railings the match has broken, as of this tick's step or the last break since: the crates honour them many times a tick, and only a break changes them.
    broken: Vec<i32>,
    /// The crates at rest, where they came to rest, on a grid of their own (Settle): what a crate moving among them may wake. Per crate, the floor it rests on; and her shape changes as of the last step (Surfaces.Shapes), -1 before the first.
    at_rest: PropStands,
    rested_on: Vec<i32>,
    shapes: i32,
    /// Per door of her, how far shut it stood when last asked (ByMovedDoors).
    doors_shut: Vec<f64>,
    /// The lists a step fills at every tick, kept from tick to tick: the crates loose over this piece and those hung on a span gone (Stirring), the crates it steps and a copy of them to stir near, the crates at rest one may reach (StirNear), and the contacts a crate meets (Blockers, Railings, Touches). Nothing keeps one past the step, and none is filled again while it is read.
    loose: Vec<i32>,
    unhung: Vec<i32>,
    stepped: Vec<i32>,
    stirring: Vec<i32>,
    reached: Vec<i32>,
    blocking: Vec<surfaces::Contact>,
    railing: Vec<surfaces::Contact>,
    /// Per crate at rest, the cell of her it rests in (CellMap, CellMap.None outside them, UnknownCell not yet looked for) and that cell's ceiling, in the cells they were looked for in; and the least grip of any crate: while the deck is no steeper, every crate at rest holds, unasked.
    rest_cells: Vec<i32>,
    rest_roofs: Vec<f64>,
    looked_in: Option<Arc<CellMap>>,
    least_grip: f64,
    /// Per crate, how this tick takes it (Turn); where its underside stood and its middle in the deck plane as the tick's move began.
    turn: Vec<u8>,
    feet_before: Vec<f64>,
    came_from: Vec<Vec2>,
}

impl Hazards {
    /// How far, in world metres, a crate at rest stands clear of the water of its cell, and the water of its ceiling, before its own water is looked for as a crate stepped looks (ShipPose.WaterHeight): what no rounding of the two reaches across.
    pub const DRY_MARGIN: f64 = 0.01;

    /// A crate at rest's cell not yet looked for.
    pub const UNKNOWN_CELL: i32 = -2;

    /// How far past a crate's reach, in metres, every body stands before it is not asked whether one is within it (RunIntoBodies): what no float32 rounding of the offset between the two reaches across.
    pub const REACH_SLACK: f64 = 0.001;

    /// The hazards of a config's ship asked of the surfaces — or of a piece of her pieces, its decks' own — its props afloat drifting with the currents, the piece's (none without).
    /// C# defaults: piece = 0, pieces = null, currents = null.
    pub fn new(
        config: Arc<MatchConfig>,
        surfaces: Shared<Surfaces>,
        piece: i32,
        pieces: Option<Shared<Pieces>>,
        currents: Option<Shared<Currents>>,
    ) -> Self {
        todo!()
    }

    /// One tick of the cargo, in a state, under a pose — the whole ship's — and before it, every funnel landing; a prop hung on a span gone by now goes with it. Once the match stands on any face but its decks (Faces), the piece has rolled past where cargo stays stowed: what is still aboard and not held breaks loose into the sea.
    pub fn step(
        &mut self,
        state: &mut MatchState,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &[SimEvent],
    ) {
        todo!()
    }

    /// The railing of hers that a railing of the Surfaces these are asked of is (Pieces.Rail).
    pub fn rail(&self, railing: i32) -> i32 {
        todo!()
    }

    /// The solid props still on board — over this piece, as of this tick's step — as a shove may land on them, numbered from first: crate n is candidate first + n. Only those within reach of the edge of a body's circle about one of the origins — beyond it no shove from there lands (ShoveResolver.Lands).
    pub fn candidates(
        &self,
        state: &MatchState,
        first: i32,
        origins: &[Vec2],
        reach: f64,
    ) -> Vec<shove_resolver::Candidate> {
        todo!()
    }

    /// A shove of a speed landing on the crate a hit names, numbered from first as Candidates() numbered it: sent at that speed weighed by the two masses — never faster than the shove: a light one goes at its speed — and the shover's, for its credit.
    pub fn shove(
        &self,
        state: &MatchState,
        hit: &shove_resolver::Hit,
        first: i32,
        speed: f64,
        tick: i32,
    ) {
        todo!()
    }

    /// Takes an amount off a span — by a seat's vault, or a crate — and breaks it when nothing is left: it is gone from Surfaces at once, under a pose. True when the span is broken.
    /// C# defaults: by = -1, byCrate = -1.
    pub fn damage(
        &mut self,
        state: &mut MatchState,
        railing: i32,
        amount: f64,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
        by: i32,
        by_crate: i32,
    ) -> bool {
        todo!()
    }

    /// Whether a player slams into the crate a contact is with — off its feet, staggered, as no walker is, and meeting it at crate_impact_speed or more: the two then part along the contact by their masses with crate_restitution of the speed they met at, as a crate running into a body does, and the crate is credited to the shove that sent the body, within credit_window. Movement holds a body that does not, as a wall would, or is pushed by it (Gives); a body frozen in a hit-stop never does.
    pub fn slams(
        &self,
        state: &MatchState,
        player: &mut PlayerState,
        contact: &surfaces::Contact,
        tick: i32,
    ) -> bool {
        todo!()
    }

    /// Whether a player, not slamming into the crate a contact is with, pushes it before it — a piece of furniture that gives way (PropKind.GivesWay), the body not held in a hit-stop: out of it, the two then share the speed into it by their masses, the crate going on at least at that speed and the body no faster. Movement holds a body against any other, as a wall would.
    pub fn gives(
        &self,
        state: &MatchState,
        player: &mut PlayerState,
        contact: &surfaces::Contact,
    ) -> bool {
        todo!()
    }
}
