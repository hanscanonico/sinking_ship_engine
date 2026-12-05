//! How the ship moves as a whole (§5b.1): her sinkage, trim and list together — heave, pitch
//! and roll; she never yaws or drifts. Her lift is the sea's weight her sections push aside,
//! cut by the sea at whatever attitude she has, acting at their centre; her weight is her own
//! at her centre of mass, and her water's at the centre of each cell's water, level with the
//! world — so water running to the low side of a wide cell takes its weight with it, the
//! free-surface effect. One implicit step moves her: the push on her and how it changes as she
//! moves — her stiffness: her lift's from her waterplane, her water's found by turning her a
//! little each way — with her inertia, the water moving with her and her damping
//! (ShipStructure), solved for where she is heading, so a long step settles her rather than
//! overshooting, and a capsize carries on from where she was. In shallow water the bottom
//! pushes back on her lowest points and drags on them as they slide (Seabed, SH32). Only +, −,
//! ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres, seconds;
//! forces as volumes of sea, moments as volumes times metres. The Godot game's NativeMotion,
//! the boxes handed to it and native_off are not here: this is the path they stood in for.
//!
//! Ported from the C# `Sinking/ShipMotion.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::seabed::Seabed;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::tilted_box::TiltedBox;
use std::sync::Arc;

/// What LiftUnder gives, by place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Lift {
    #[default]
    Volume = 0,
    X = 1,
    Y = 2,
    Z = 3,
    Highest = 4,
    Area = 5,
    Ahead = 6,
    Abeam = 7,
    AheadAhead = 8,
    AheadAbeam = 9,
    AbeamAbeam = 10,
}

impl Lift {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 11;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Lift> {
        match value {
            0 => Some(Lift::Volume),
            1 => Some(Lift::X),
            2 => Some(Lift::Y),
            3 => Some(Lift::Z),
            4 => Some(Lift::Highest),
            5 => Some(Lift::Area),
            6 => Some(Lift::Ahead),
            7 => Some(Lift::Abeam),
            8 => Some(Lift::AheadAhead),
            9 => Some(Lift::AheadAbeam),
            10 => Some(Lift::AbeamAbeam),
            _ => None,
        }
    }
}

/// How the ship moves as a whole (§5b.1): her sinkage, trim and list together — heave, pitch and roll; she never yaws or drifts. Her lift is the sea's weight her sections push aside, cut by the sea at whatever attitude she has, acting at their centre; her weight is her own at her centre of mass, and her water's at the centre of each cell's water, level with the world — so water running to the low side of a wide cell takes its weight with it, the free-surface effect. One implicit step moves her: the push on her and how it changes as she moves — her stiffness: her lift's from her waterplane, her water's found by turning her a little each way — with her inertia, the water moving with her and her damping (ShipStructure), solved for where she is heading, so a long step settles her rather than overshooting, and a capsize carries on from where she was. In shallow water the bottom pushes back on her lowest points and drags on them as they slide (Seabed, SH32). Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres, seconds; forces as volumes of sea, moments as volumes times metres. The Godot game's NativeMotion, the boxes handed to it and native_off are not here: this is the path they stood in for.
#[derive(Clone, Debug)]
pub struct ShipMotion {
    g: f64,
    /// Per section: where along her and how long; and its outline's points, z then y, from its first point's place in the run of all of them, so many.
    x: Vec<f64>,
    length: Vec<f64>,
    first: Vec<i32>,
    count: Vec<i32>,
    points: Vec<f64>,
    /// Per section: its whole outline's shoelace sums — twice its area, and its moments in z and y times six — and its outline's convex corners, z then y, from their first's place in the run of all of them, so many: whichever of its points stands highest or lowest along any up is one of these.
    whole: Vec<f64>,
    corner_first: Vec<i32>,
    corner_count: Vec<i32>,
    corners: Vec<f64>,
    /// Per point of every outline, three to a point in the run of all of them: the shoelace's terms for its edge from the point before it round its outline — twice the area it sweeps, and that times the two points' z and y added — as Lifted works them out where both stand under the sea.
    edges: Vec<f64>,
    /// Per section, its outline's points in stretches of Stretch from its first, the last shorter: the box about each stretch's points, its least and most z then y, four to a stretch from the first's place in the run of all of them. Lifted takes a stretch wholly over or under the sea's line whole.
    stretch_first: Vec<i32>,
    stretches: Vec<f64>,
    /// Per section, the box about its whole outline: its least and most z then y, four to a section. Lifted leaves a section's corners unasked where the box stands it wholly over or under the sea's line, no higher over it than a section before it stands.
    outline_boxes: Vec<f64>,
    /// Per section, its convex corners in runs of CornerRun from its first, the last shorter: the box about each run's corners, its least and most z then y, four to a run from the first's place in the run of all of them. Lifted tells a section the sea's line cuts by them (Across).
    corner_run_first: Vec<i32>,
    corner_runs: Vec<f64>,
    /// Her centre of mass, x, y, z; her own weight as a volume of sea; her inertia for pitch and roll as that volume times the radius of gyration squared, and the share of it the water moving with her adds; her damping, heave, pitch, roll: its share of critical as she rests intact, times her stiffness there; how hard a hull going down is dragged, and the waterplane it is dragged by.
    centre: Vec<f64>,
    own: f64,
    pitch_inertia: f64,
    roll_inertia: f64,
    added: f64,
    damping: Vec<f64>,
    resting: Vec<f64>,
    drag: f64,
    plan: f64,
    /// Where a section's outline crosses the sea's line, along the line then z and y, while it is cut — more than two only where the line crosses a deckhouse too — and how many numbers of it are in: never more than three for each of its points.
    crossings: Vec<f64>,
    crossed: i32,
    /// The last LiftUnder() worked out — the bake asks it again of each state it keeps, to move her on from it and to measure her bending: the bits of the rotation and the sea it was asked of, and its answer with each section's share; and the one worked out before it, asked again where a step is taken over from the state it left, once the state it came to is measured (SinkStepper.Advance's halvings, SinkBake's landings). The one let go has the next worked into its arrays, the bits asked are read into _asking, and the waterplane is summed in _plane: nothing is made as she is stepped.
    lift_asked: Vec<i64>,
    lift_made: Vec<f64>,
    lift_shares: Vec<f64>,
    lift_asked_before: Vec<i64>,
    lift_made_before: Vec<f64>,
    lift_shares_before: Vec<f64>,
    asking: Vec<i64>,
    plane: Vec<f64>,
    /// Where a cell's water has its centre, as Loaded reads each in turn.
    middle: Vec<f64>,
    /// The bottom under her, or null where the sea is too deep for her to reach it.
    seabed: Option<Seabed>,
}

impl ShipMotion {
    /// How far she is turned to learn how her water's push changes, in radians.
    pub const NUDGE: f64 = 1e-3;

    /// Below this a length, an area or a stiffness is none.
    pub const EPSILON: f64 = 1e-12;

    /// How many places LiftUnder gives.
    pub const LIFT_COUNT: i32 = 11;

    const LIFT_VOLUME: i32 = (Lift::Volume as i32);

    const LIFT_X: i32 = (Lift::X as i32);

    const LIFT_Y: i32 = (Lift::Y as i32);

    const LIFT_Z: i32 = (Lift::Z as i32);

    const LIFT_HIGHEST: i32 = (Lift::Highest as i32);

    const LIFT_AREA: i32 = (Lift::Area as i32);

    const LIFT_AHEAD: i32 = (Lift::Ahead as i32);

    const LIFT_ABEAM: i32 = (Lift::Abeam as i32);

    const LIFT_AHEAD_AHEAD: i32 = (Lift::AheadAhead as i32);

    const LIFT_AHEAD_ABEAM: i32 = (Lift::AheadAbeam as i32);

    const LIFT_ABEAM_ABEAM: i32 = (Lift::AbeamAbeam as i32);

    /// How many points of an outline make a stretch (_stretches).
    const STRETCH: i32 = 8;

    /// How many of a section's convex corners make a run of them (_cornerRuns).
    const CORNER_RUN: i32 = 4;

    /// The motion of a structure under the sea's constants, resting intact with the sea rest up her, level, over a bottom depth under the still sea.
    /// C# defaults: depth = double.PositiveInfinity.
    pub fn new(structure: Arc<ShipStructure>, sea: Arc<SeaPhysics>, rest: f64, depth: f64) -> Self {
        todo!()
    }

    /// Her centre of mass, x, y, z.
    pub fn centre(&self) -> &[f64] {
        todo!()
    }

    /// Whether her hull rests on the bottom with her rotation and the sea sea up her.
    pub fn grounded(&self, rotation: &[f64], sea: f64) -> bool {
        todo!()
    }

    /// How far the highest point of her outline stands over the sea standing sea up her under a rotation, along the world's up: under it when negative.
    pub fn highest(&self, rotation: &[f64], sea: f64) -> f64 {
        todo!()
    }

    /// The sea's height up her, along the world's up from her origin, with her rotation and her centre of mass rise over the sea.
    pub fn sea_at(&self, rotation: &[f64], rise: f64) -> f64 {
        todo!()
    }

    /// Moves next — state's water already moved over seconds — to where she is at the step's end: her rotation, the sea's height up her, her motion's rates and her roll stiffness. The boxes are her cells' water at any attitude, left turned to the new one.
    pub fn move_(
        &mut self,
        state: &FloodState,
        next: &mut FloodState,
        boxes: &[TiltedBox],
        seconds: f64,
    ) {
        todo!()
    }

    /// The rise, pitch and roll that would bring her to rest from a rotation with lift (LiftUnder) and no water of her own, to first order: her push solved against her stiffness.
    pub fn rest_turn(&self, rotation: &[f64], lift: &[f64]) -> Vec<f64> {
        todo!()
    }

    /// The longest step a state can take without her lost stability running away within it, in seconds, from her roll stiffness: infinite while she is stable.
    pub fn steady_step(&self, state: &FloodState) -> f64 {
        todo!()
    }

    /// Her sections under the sea standing sea up her, under a rotation (Lift's places): the volume they push aside and its centre, x, y, z; how far the highest point of her outline stands over the sea — under it when negative; and her waterplane — each section's chord along the sea swept along her as a strip — its area and, about her centre of mass along the world's forward and athwartships axes, its first moments and its second. Each section's own share of the volume goes into bySection when it has a place for each (HullGirder).
    /// C# defaults: bySection = null.
    pub fn lift_under(
        &mut self,
        rotation: &[f64],
        sea: f64,
        by_section: Option<&[f64]>,
    ) -> Vec<f64> {
        todo!()
    }

    /// LiftUnder() as its memo keeps it, not copied: read at once and never written — it is worked into again once two others have been asked (Move, HullGirder.Measure).
    /// C# defaults: bySection = null.
    pub fn lift_kept(
        &mut self,
        rotation: &[f64],
        sea: f64,
        by_section: Option<&[f64]>,
    ) -> Vec<f64> {
        todo!()
    }
}
