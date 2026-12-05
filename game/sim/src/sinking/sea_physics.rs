//! The physics' constants, the same for every ship (§5b.2): the sea, the air, how much of each
//! kind of cell water can fill, the step's limits, and the stages of the physics, each switched
//! on by the milestone that builds it. The numbers live in Data/physics/sea.json. SinkStepper
//! reads them (D13).
//!
//! Ported from the C# `Sinking/SeaPhysics.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::flood_cell;

/// The physics' constants, the same for every ship (§5b.2): the sea, the air, how much of each kind of cell water can fill, the step's limits, and the stages of the physics, each switched on by the milestone that builds it. The numbers live in Data/physics/sea.json. SinkStepper reads them (D13).
#[derive(Clone, Debug)]
pub struct SeaPhysics {
    /// In m/s², kg/m³ and Pa.
    pub gravity: f64,
    pub sea_density: f64,
    pub air_density: f64,
    pub air_pressure: f64,
    /// The share of the ideal flow a real opening passes.
    pub discharge: f64,
    /// A cell filled to its ceiling keeps a thin imaginary surface over it, this share of its floor, so the push of the water behind it passes on (§5b.1).
    pub full_surface: f64,
    /// How hard a hull going down broadside is dragged by the water: the drag coefficient of her waterplane, est.
    pub sink_drag: f64,
    /// How far under the sea, in metres, the top of a hull that has gone is followed before the bake stops: past where anything of her is seen or stood on.
    pub gone_depth: f64,
    /// The share of a cell water can fill, by FloodCell.CellKind, where the cell states none.
    pub permeability_accommodation: f64,
    pub permeability_machinery: f64,
    pub permeability_cargo: f64,
    pub permeability_stores: f64,
    pub permeability_void: f64,
    pub permeability_bunker: f64,
    pub permeability_open_well: f64,
    /// Green water over an open well's edge (ShippedWater), est.: the share of the ideal weir flow that comes over, and how far over the still sea a crest stands — and under it a trough — as a share of the wave height.
    pub shipping_discharge: f64,
    pub wave_reach: f64,
    /// The Froude number of the front of a cell's first water running over its dry floor as a thin gravity current (WaterFronts), est.: Huppert &amp; Simpson's 1.19 for a current much thinner than the space over it.
    pub spread_froude: f64,
    /// In kg/m³.
    pub steel_density: f64,
    /// The seabed: this many contacts hold her weight sunk this far into it, in metres, and slide on it against this friction.
    pub seabed_contacts: i32,
    pub seabed_sink: f64,
    pub seabed_friction: f64,
    /// The step's least and greatest length in seconds, and the most a step may turn or sink her: degrees of list and of trim, metres.
    pub step_min: f64,
    pub step_max: f64,
    pub step_list_deg: f64,
    pub step_trim_deg: f64,
    pub step_sink: f64,
    /// A lurch: the list changing faster than this, in degrees a second, warned at least this many seconds ahead.
    pub lurch_rate_deg: f64,
    pub lurch_warning: f64,
    /// The timeline keeps a state only where its neighbours, read between, would miss its water or her height in the sea by more than KeepLevel metres, her attitude by more than KeepTurnDeg degrees, or a pocket's pressure by more than KeepAir metres of sea — or whether a cell holds one at all (§5b.4, est.).
    pub keep_level: f64,
    pub keep_turn_deg: f64,
    pub keep_air: f64,
    /// A pocket holding less air than this, in m³ at the atmosphere's pressure, is gone: its cell's water moves as though its air were free (§5b.1, est.).
    pub pocket_least: f64,
    /// Things that give way (§5b.1, est.): a funnel creaks once she stands this share of the way to a limit of its stays, and its fall is warned at least FallWarning seconds ahead; the hull creaks once its bending reaches this share of its strength; a cell's lamps hang this far under its ceiling, in metres, and once its water reaches them its lights are out for good.
    pub creak_share: f64,
    pub fall_warning: f64,
    pub stressed_share: f64,
    pub lamp_drop: f64,
    /// Breaking (§5b.1, SH33, est.): a weak spot whose bending reaches its strength starts a hinge, and over HingeSeconds the hinge falls to keeping HingeKeeps of that strength; still overloaded then, the pieces part there. Never more than MostPieces, none shorter than ShortestPiece of her length. Each piece's decks are torn back Tear metres from the cut, past which nothing stands.
    pub hinge_keeps: f64,
    pub hinge_seconds: f64,
    pub most_pieces: i32,
    pub shortest_piece: f64,
    pub tear: f64,
    /// The stages of the physics (§5b.3), each off until its milestone switches it on: bending is measured and reported from SH31, and breaks the hull at its weak spots once breaking is on (SH33).
    pub flooding: bool,
    pub attitude: bool,
    pub air: bool,
    pub failures: bool,
    pub bending: bool,
    pub capsized_movement: bool,
    pub breaking: bool,
}

impl SeaPhysics {
    /// Where the numbers are, under the Data folder.
    pub const PATH: &str = "physics/sea.json";

    /// The constants in the Data folder at a path.
    pub fn load_default(data_root: &str) -> SeaPhysics {
        todo!()
    }

    /// The share of a cell of a kind water can fill.
    pub fn permeability(&self, kind: flood_cell::CellKind) -> f64 {
        todo!()
    }

    /// Every reason these constants cannot be read; empty when they can.
    pub fn problems(&self) -> Vec<String> {
        todo!()
    }
}
