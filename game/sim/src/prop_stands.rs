//! Where her solid props stand as Surfaces was last told (SH10, #273): each an upright circle —
//! its underside's point, its radius, its height and whether its top is a lid — on a grid of
//! Cell squares over her bounds, so a question about a point looks only at the props in the
//! cells within its reach. A saloon laid with tables and chairs costs a body's step, a bot's
//! probe or a crate's contact no more than a hold of cargo. It holds nothing it is not told:
//! every prop gone until told where it stands. (In the Godot game the grid is the extension's
//! where that is loaded, to the same answers; here there is the one.)
//!
//! Ported from the C# `PropStands.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::prop_state::PropState;
use crate::rect2::Rect2;
use crate::ship_layout::ShipLayout;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Where her solid props stand as Surfaces was last told (SH10, #273): each an upright circle — its underside's point, its radius, its height and whether its top is a lid — on a grid of Cell squares over her bounds, so a question about a point looks only at the props in the cells within its reach. A saloon laid with tables and chairs costs a body's step, a bot's probe or a crate's contact no more than a hold of cargo. It holds nothing it is not told: every prop gone until told where it stands. (In the Godot game the grid is the extension's where that is loaded, to the same answers; here there is the one.)
#[derive(Clone, Debug)]
pub struct PropStands {
    /// Per prop of the layout: its radius and height; 1 for a solid one, and 1 for a solid one whose top is a lid (PropKind.Lid); where its underside stands as last told; and 1 while it stands nowhere — lost, held, hung, never solid or never told.
    pub radii: Vec<f64>,
    pub heights: Vec<f64>,
    pub solid: Vec<u8>,
    pub lids: Vec<u8>,
    pub feet: Vec<Vec3>,
    pub gone: Vec<u8>,
    /// The widest prop's radius: how far a prop reaches out of the cell its middle is in; how many props stand; and per prop, StandAll()'s mark of those it stands.
    widest: f64,
    standing_count: i32,
    marked: Vec<u8>,
    /// The grid: where its first cell's corner stands and how many cells it is across x and z; per cell, the props whose middles stand in it, in index order, and how many stand in it or the cells round it — none, and a question within a cell of it is answered at once; per prop, its cell, or -1 while it is gone.
    origin: Vec2,
    columns: i32,
    rows: i32,
    cells: Vec<Vec<i32>>,
    round: Vec<i32>,
    cell_of: Vec<i32>,
}

impl PropStands {
    /// How wide a cell of the grid is, in metres: a laid table and its chairs to a few cells.
    pub const CELL: f64 = 2.0;

    /// How much wider than its reach Near() looks, in metres: past any rounding of a point's distance, single precision or double, at her size.
    pub const SLACK: f64 = 0.001;

    /// The props of a layout, every one gone, on a grid over bounds — a point off it counts as in its nearest edge cell.
    pub fn new(layout: Arc<ShipLayout>, bounds: Rect2) -> Self {
        todo!()
    }

    pub fn count(&self) -> i32 {
        todo!()
    }

    /// Stands each solid prop of those given loose where it has it, and none of the others — told of every prop at once, as a tick or a bot's reading starts: one where it stood costs no more than the looking, and none is taken off unless one standing is missing.
    pub fn stand_all(&mut self, props: &[PropState]) {
        todo!()
    }

    /// Stands a crate where it has it, if it is loose and solid, else nowhere — told of one crate as it moves, the others as they were.
    pub fn stand(&mut self, crate_: &PropState) {
        todo!()
    }

    /// A prop standing at a point, whatever its kind, in the cell its middle is in.
    pub fn put(&mut self, prop: i32, at: Vec3) {
        todo!()
    }

    /// Stands a prop nowhere.
    pub fn take(&mut self, prop: i32) {
        todo!()
    }

    /// Every prop standing nowhere.
    pub fn clear(&mut self) {
        todo!()
    }

    /// Every prop standing whose circle may come within a reach of the ship-plane point x, z — a box about it Slack wider, so some may not, and none a question's own rounding would find is left out — in index order; never the one excepted.
    /// C# defaults: exceptProp = -1.
    pub fn near(&self, x: f64, z: f64, reach: f64, except_prop: i32) -> Vec<i32> {
        todo!()
    }

    /// Near, into a list of the asker's, emptied first: what a question asked at every step a bot probes reads with nothing made.
    /// C# defaults: exceptProp = -1.
    pub fn near_into(&self, found: &mut Vec<i32>, x: f64, z: f64, reach: f64, except_prop: i32) {
        todo!()
    }

    /// Whether the ship-plane point x, z is within a prop's circle.
    pub fn covers(&self, prop: i32, x: f64, z: f64) -> bool {
        todo!()
    }

    /// How high a prop's top stands.
    pub fn top(&self, prop: i32) -> f64 {
        todo!()
    }
}
