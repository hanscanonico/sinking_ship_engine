//! How bodies move (D8), one tick's steps of it as MatchSim calls them in §4's order: walking,
//! friction and gravity as velocity; the move itself, met by blockers, railings and the other
//! bodies; what each body stands on after it; and in the sea, how a swimmer floats, rests on a
//! bottom, ducks under a ceiling and climbs out. What stands where it asks Surfaces (D6, D13);
//! a railing a vault damages, Hazards. The stamina, the shoves and the cold stay MatchSim's.
//! Bodies push bodies (§6): their circles separate, and two meeting part along the line between
//! them as bodies of one mass do, with body_restitution of the speed they met at — a fast body
//! hands over part of its speed to the one it hits. A staggered body running into one still on
//! its feet at body_impact_speed or more bowls it over: shoving into a crowd is a bowling ball.
//! A tick moves its bodies on whichever of her faces are floors then (SH32, §5b.3): the match
//! stands in the frame of the axis Faces finds up — every body's points turned into it for the
//! tick, its heights along that up, its plane that of the floors — and a body is upright to the
//! world on any face. A floor tilted past a body's stand limit (SeatRules) is in the band where
//! it does not walk: braced, it holds where it is, up to brace_holds_to; else it slides down it
//! into the corner and rests there, free to move along the corner, never away from it. Once she
//! has broken (SH33) a Movement moves the bodies on one piece of her (Pieces): in the frame of
//! that piece's own faces, its points in that piece's space. Moving water moves bodies in it
//! (Currents, #616): a swimmer swims relative to the water, and a wader is pushed by it, the
//! more the deeper, and swept off its feet into the water once its depth times the current's
//! speed reaches topple_hv (Swept). Water falling through a hole in a floor knocks a body under
//! it off its feet, and dunks a swimmer and throws it outward; air going free out of a pocket
//! blows a swimmer by its way out clear (Falls, #631). A ghost's Movement (GhostWalk, #655)
//! moves one body that is in no match by the same steps: water neither slows nor grips it less,
//! no slope pulls it downhill, and it holds to a crate or a railing as to a wall — it shoves,
//! slams, vaults and damages nothing — so it needs no Hazards. The Godot game reads the grid's
//! cell from its data wherever it makes a grid; here the match's index rules are handed in as
//! it is made (MatchConfig.Grid).
//!
//! Ported from the C# `Movement.cs`.

use crate::brawl_rules::BrawlRules;
use crate::currents::Currents;
use crate::faces::Faces;
use crate::falls::Falls;
use crate::hazards::Hazards;
use crate::index_rules::IndexRules;
use crate::match_state::MatchState;
use crate::player_state::PlayerState;
use crate::seat_rules::SeatRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
use crate::spatial_index::SpatialIndex;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// How bodies move (D8), one tick's steps of it as MatchSim calls them in §4's order: walking, friction and gravity as velocity; the move itself, met by blockers, railings and the other bodies; what each body stands on after it; and in the sea, how a swimmer floats, rests on a bottom, ducks under a ceiling and climbs out. What stands where it asks Surfaces (D6, D13); a railing a vault damages, Hazards. The stamina, the shoves and the cold stay MatchSim's. Bodies push bodies (§6): their circles separate, and two meeting part along the line between them as bodies of one mass do, with body_restitution of the speed they met at — a fast body hands over part of its speed to the one it hits. A staggered body running into one still on its feet at body_impact_speed or more bowls it over: shoving into a crowd is a bowling ball. A tick moves its bodies on whichever of her faces are floors then (SH32, §5b.3): the match stands in the frame of the axis Faces finds up — every body's points turned into it for the tick, its heights along that up, its plane that of the floors — and a body is upright to the world on any face. A floor tilted past a body's stand limit (SeatRules) is in the band where it does not walk: braced, it holds where it is, up to brace_holds_to; else it slides down it into the corner and rests there, free to move along the corner, never away from it. Once she has broken (SH33) a Movement moves the bodies on one piece of her (Pieces): in the frame of that piece's own faces, its points in that piece's space. Moving water moves bodies in it (Currents, #616): a swimmer swims relative to the water, and a wader is pushed by it, the more the deeper, and swept off its feet into the water once its depth times the current's speed reaches topple_hv (Swept). Water falling through a hole in a floor knocks a body under it off its feet, and dunks a swimmer and throws it outward; air going free out of a pocket blows a swimmer by its way out clear (Falls, #631). A ghost's Movement (GhostWalk, #655) moves one body that is in no match by the same steps: water neither slows nor grips it less, no slope pulls it downhill, and it holds to a crate or a railing as to a wall — it shoves, slams, vaults and damages nothing — so it needs no Hazards. The Godot game reads the grid's cell from its data wherever it makes a grid; here the match's index rules are handed in as it is made (MatchConfig.Grid).
pub struct Movement {
    rules: Arc<BrawlRules>,
    hazards: Option<Shared<Hazards>>,
    faces: Shared<Faces>,
    grid: Arc<IndexRules>,
    /// The piece of her whose bodies it moves: 0, the whole ship, until she breaks.
    piece: i32,
    /// The Surfaces of the frame the tick stands in.
    surfaces: Shared<Surfaces>,
    /// The bodies of the piece on a grid of the frame the tick stands in (SpatialIndex), each numbered by its place in the list last put on it; and that frame.
    crowd: SpatialIndex,
    crowd_up: i32,
    climb_ticks: i32,
    stagger_ticks: i32,
    credit_window_ticks: i32,
    /// The currents of the piece (Currents), or null for none; the piece's own pose the tick stands under, and the frame it stands in (Face).
    currents: Option<Shared<Currents>>,
    piece_pose: Option<Arc<ShipPose>>,
    up: i32,
    /// Per seat, the current forces found where it was this tick, x/z in the tick's frame: none for a body out of the water, in the air, climbing or frozen.
    flowing: Vec<Vec2>,
    /// The pours and blasts of the piece (Falls), or null for none; the tick it stands at; and per seat, 1 where a pour knocked it off its feet this tick.
    falls: Option<Shared<Falls>>,
    tick: i32,
    knocked: Vec<u8>,
    /// Whether the bodies it moves are a ghost's (GhostWalk): set once, as it is made.
    pub ghost: bool,
}

impl Movement {
    /// How many times a tick's contacts are resolved, at most. In one pass each contact is met where the body stood before it, so a body pushed two ways — into a corner, between a doorway's jambs, against a wall by a crowd — can end inside one wall or slip through a gap narrower than itself. Four passes settle a body wedged between two walls and another body; they stop as soon as nothing moves. A body they leave pressed into walls or railings by more than it gives had no room where it went (Unsqueeze).
    pub const CONTACT_PASSES: i32 = 4;

    /// How far one pass of Bodies may push a body before the pairs it took from the grid at its start may miss one (Pairs): a pair it skipped was more than four of these farther apart than touching then, and once it has pushed any body this far it scans every pair left instead, so such a pair ends it at least two of these out of touch.
    pub const CROWD_DRIFT: f64 = 0.1;

    /// How far over its feet a body in the air steps (Blockers): nothing but a hair, so a deck it stood on — its height a 64-bit float, its feet a 32-bit one in the Godot game — is under it.
    pub const AIR_STEP: f64 = 0.001;

    /// A little more than a float32's relative step (2^-23): taken off a value, at least one float32 step down from it (Ceilings).
    pub const FLOAT32STEP: f64 = 1.2e-7;

    /// C# defaults: piece = 0, currents = null, falls = null.
    pub fn new(
        rules: Arc<BrawlRules>,
        faces: Shared<Faces>,
        hazards: Option<Shared<Hazards>>,
        grid: Arc<IndexRules>,
        piece: i32,
        currents: Option<Shared<Currents>>,
        falls: Option<Shared<Falls>>,
    ) -> Self {
        todo!()
    }

    /// Stands a state's match on the faces of its piece that are floors under a pose — the piece's — for a tick: in the frame Faces finds up, the points of every seat on the piece turned into it — a body standing as it turns to another loses its footing, its fall measured from there, and a climb lets go. Returns the pose as that frame reads it.
    pub fn face(
        &mut self,
        state: &mut MatchState,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &[SimEvent],
    ) -> Arc<ShipPose> {
        todo!()
    }

    /// The points of every seat on its piece back from the tick's frame into the piece's space, as a snapshot keeps them (D5).
    pub fn unface(&self, state: &MatchState) {
        todo!()
    }

    /// The Surfaces of the frame the tick stands in: what every rule of the tick asks.
    pub fn surfaces(&self) -> Shared<Surfaces> {
        todo!()
    }

    /// How tall a player is where it is now, in the frame the tick stands in (BrawlRules.HeightAt): crawl_height in a crawl space, body_height anywhere else.
    pub fn height_of(&self, player: &PlayerState) -> f64 {
        todo!()
    }

    /// The seats of live whose circles a body's at any of the points (x/z) could reach across reach, in seat order: every one that comes that near, and some a little farther, off the grid — who a shove from there could land on.
    pub fn around(
        &mut self,
        live: &[PlayerState],
        points: &[Vec2],
        reach: f64,
    ) -> Vec<PlayerState> {
        todo!()
    }

    /// Walking, friction and gravity, as velocity, each body by its own rules: its seat's of rulesBySeat, indexed by seat (SeatRules). Gravity is the world's, turned into ship space by the pose; a grounded body feels its downhill part only once it has lost its grip — staggered, or idle on a deck steeper than its grip angle. On a floor tilted past its stand limit it does not walk — both angles lower for a body standing in water (BrawlRules.WetAngle): a brace holds where it is up to brace_holds_to, the same for everyone, and a body that does not brace slides into the corner and walks only along it (Slid). Wading slows a walk, the more the deeper (WadeSpeed), crawling to crawl_speed, and what a body holds to its walk cap (#273); the current there pushes a wader's walk by current_wade_share of it in water wade_depth deep, less in shallower (Currents). A pour landing on a grounded body pour_topple or harder staggers it fall_stagger_per_m for every metre it fell, and knocks it into water deep enough to swim (Swept). Swimming is Swim's. A body frozen in a hit-stop feels none of it, and its stagger waits.
    pub fn forces(
        &mut self,
        live: &[PlayerState],
        pose_now: &Arc<ShipPose>,
        rules_by_seat: &[Arc<SeatRules>],
    ) {
        todo!()
    }

    /// The speed a jump so high leaves the ground at, gravity pulling fall down the frame it rises in: the take-off whose apex, stepped tick by tick as Forces and Move step it, is that height — v² − g·dt·v − 2·g·h = 0.
    pub fn take_off(fall: f64, height: f64) -> f64 {
        let drop = fall * Ticks::SECONDS_PER_TICK;
        (drop + SimMath::sqrt((drop * drop) + (8.0 * fall * height))) * 0.5
    }

    /// Whether a player may leave the ground in a jump under a pose: on its feet, gravity pulling down the frame, and standing — a crawler never jumps.
    pub fn can_leap(&self, player: &PlayerState, pose_now: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// A player leaves the ground in a jump so high under a pose: the take-off speed up the frame whose apex is that height (TakeOff); along the world's up, gravity's own way back, it carries the share across the face that goes with it.
    pub fn leap(&self, player: &mut PlayerState, pose_now: &Arc<ShipPose>, height: f64) {
        todo!()
    }

    /// Integration, then contacts: blockers, then railings, then bodies pushing each other apart and parting pair by pair in seat order (Bodies), pass after pass until nothing moves. Walls and rails have the last word — the last pass stops before bodies push — so a crowd may end a tick pressed together, never inside a wall: a body they cannot both hold out, squeezed between them, goes back to where its step began (Unsqueeze). A climber is where its climb has it, and takes no part. Returns each seat's feet height before it moved, by seat of the state.
    pub fn move_(
        &mut self,
        state: &MatchState,
        live_seats: &[PlayerState],
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &[SimEvent],
    ) -> Vec<f64> {
        todo!()
    }

    /// What each body stands on. A grounded body follows its surface up and down within step_height; past an edge deeper than that it falls. A falling body lands on the highest surface it comes down onto, staggered by the drop — a jump's by the drop below where it left, so its own height costs nothing. A swimmer's height is the water's (ComeToRest).
    pub fn ground(
        &self,
        live: &[PlayerState],
        tick: i32,
        events: &mut Vec<SimEvent>,
        feet_before: &[f64],
    ) {
        todo!()
    }

    /// Whether a player, not swimming, is in the sea: in the air, its feet under it over a bottom wade_depth deep or more — it lands on a shallower one; on a surface, wade_depth under it or more.
    pub fn in_the_sea(&self, player: &PlayerState, pose_now: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// How deep the sea stands over a surface under a point's x/z.
    pub fn sea_over(&self, surface: i32, feet: Vec3, pose_now: &Arc<ShipPose>) -> f64 {
        todo!()
    }

    /// Whether a player, in water so deep over the floor under it, is swept off its feet: that depth times the speed of the current Forces found it in this tick reaches topple_hv, or a pour knocked it down there (Forces) in water stand_depth deep or more. A swimmer there finds no footing; a wader goes into the water.
    pub fn swept(&self, player: &PlayerState, depth: f64) -> bool {
        todo!()
    }

    /// After this tick's move: on the bottom, if it went under it; at rest, if it rose to it, or sank onto it no faster than the water floats a body. The water it is in is its own (BodyWater): the one over the floor it went under, never the cell's under that floor, and the sea's outside her walls. Over water standing far under it — past an edge, another cell's — it has not risen to where it floats: it falls there, never put down. Rising past where it floats — air going free lifts it faster than the water does (Swim) — it stops with its head under the deck over it, as a body in the air does (Ceilings), and loses its upward speed.
    pub fn come_to_rest(
        &self,
        player: &mut PlayerState,
        feet_before: f64,
        pose_now: &Arc<ShipPose>,
    ) {
        todo!()
    }

    /// A swimmer whose feet, come from feetBefore's height, are out of the water over a floor of hers (BodyWater.DryFloor) is in the sea no more: it stands on that floor within a step of it, and falls to it from higher, as any body in the air. True when so.
    pub fn leaves_water(
        &self,
        player: &mut PlayerState,
        feet_before: f64,
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &[SimEvent],
    ) -> bool {
        todo!()
    }

    /// A swimmer pressing toward a way out that Surfaces finds (ClimbOut) within its climb reach starts up it: climb_time, or longer up a ladder at its ladder speed — both its rules', mine (SeatRules).
    pub fn start_climb(
        &self,
        player: &mut PlayerState,
        pose_now: &Arc<ShipPose>,
        mine: &Arc<SeatRules>,
    ) {
        todo!()
    }

    /// A climb rises an equal share of the rest of the way each tick, hanging at the edge — up her side, outside her shell (ShipStructure.OffHull) — and steps over it at walk_speed at the end, to stand where it was going. Where that is gone — the deck collapsed under it — the climber lets go, back into the sea.
    pub fn climb(&self, player: &mut PlayerState, tick: i32, events: &[SimEvent]) {
        todo!()
    }

    /// Out of the sea, standing on a surface: the shove or the crate that put it there no longer counts.
    pub fn stand(
        &self,
        player: &mut PlayerState,
        surface: i32,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        todo!()
    }
}
