//! Where the ship stands in the world at one tick, and the water in and around her, as
//! SinkSchedule answers it. The sea outside is the world plane y = 0; the water inside her is
//! each cell's own, level with the world at its own height (D7). Transform takes a ship-local
//! point to the world; a point is wet below the water it is in — its cell's, or the sea's
//! outside every cell. A value: nothing changes a pose once SinkSchedule has handed it out. The
//! schedule builds a tick's pose once and hands that one to everyone who asks for the tick
//! (SinkSchedule.PoseAt) — the sim, the planners, the display — so a reader that wants other
//! values makes a pose of its own (Pieces, Faces), never edits the one it holds.
//!
//! Ported from the C# `ShipPose.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::basis::Basis;
use crate::funnel_fall::FunnelFall;
use crate::sinking::cell_map::CellMap;
use crate::sinking::water_fronts::WaterFronts;
use crate::transform3d::Transform3D;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// Where the ship stands in the world at one tick, and the water in and around her, as SinkSchedule answers it. The sea outside is the world plane y = 0; the water inside her is each cell's own, level with the world at its own height (D7). Transform takes a ship-local point to the world; a point is wet below the water it is in — its cell's, or the sea's outside every cell. A value: nothing changes a pose once SinkSchedule has handed it out. The schedule builds a tick's pose once and hands that one to everyone who asks for the tick (SinkSchedule.PoseAt) — the sim, the planners, the display — so a reader that wants other values makes a pose of its own (Pieces, Faces), never edits the one it holds.
pub struct ShipPose {
    pub sink: f64,
    pub trim_deg: f64,
    pub heel_deg: f64,
    pub transform: Transform3D,
    /// Per cell of Cells, in her cells' order, the world height its water stands at — over its ceiling once it is full, as the push of the water behind it does (§5b.1). Empty for a ship without cells or an authored fixture: inside her the water is then the sea's.
    pub levels: Vec<f64>,
    /// Per cell, as Levels is, the pressure of the air trapped in it — its pocket (SinkAir) — in metres of sea over nothing, or 0 where its air is free. Empty where Levels is.
    pub pockets: Vec<f64>,
    pub cells: Option<Arc<CellMap>>,
    /// Per cell, as Levels is, what lights it (ShipPower.Power): 2 her generator, 1 her emergency power, 0 nothing — dark. Empty where Levels is: lit throughout, as before the physics (SH31).
    pub lit: Vec<u8>,
    /// How fast water passes each opening the physics moves it through at this tick, in m³ a second, either way, as the bake found it (SinkTimeline.Flow), in the order of Passages, their names — the whole ship's, every piece's pose sharing them. Empty before the hit and without a physical sinking: a pour is then read off the water either side of it. Presentation reads it, and the match the currents it drives (Currents, #616); never in a snapshot or the digest, as it is the timeline's, which the match already has (D5, D11).
    pub passages: Vec<String>,
    pub flows: Vec<f64>,
    /// The watertight doors the ship is shutting or has shut, by name: how far shut, 0…1. A door not here stands open.
    pub doors_shut: IndexMap<String, f64>,
    /// What has failed (SinkFailures), by name — an opening, or a watertight wall's panel: 1 leaking, 2 given way, for good. One not here holds as it was built.
    pub opened: IndexMap<String, i32>,
    /// Her funnels' falls (FunnelFall) by this tick: those warned of — creaking, falling or down — never one still to come (D10); and of them those that have landed, lying where they fell (FallenFunnels).
    pub falls: Vec<FunnelFall>,
    pub felled: Vec<FunnelFall>,
    /// What an authored fixture's events have done by this tick, and what they telegraph now — derived from (scenario, tick) like the rest of the pose, never stored (D5). The platforms, by name, that have collapsed: no longer surfaces.
    pub collapsed: Vec<String>,
    /// The platforms, by name, whose collapse is telegraphed now: standing, not for long.
    pub collapsing: Vec<String>,
    /// The layout's railings, by index, that have failed.
    pub broken_railings: Vec<i32>,
    /// The heel the lurch telegraphed now will swing by, signed as HeelDeg; 0 for none.
    pub lurch_warning: f64,
    /// The heel the lurch under way swings by at its height, signed; 0 for none. Its part of the swing is already in HeelDeg.
    pub lurch: f64,
    /// A hull that breaks (SH33): per piece of her (SinkTimeline.Spans) its own pose — where it stands in the world, its own cells' water and air; this pose itself the whole ship's, the first — and the pieces she is in at this tick, aft to fore. Empty, and the whole ship alone, for a hull that never breaks.
    pub pieces: Vec<Arc<ShipPose>>,
    pub standing: Vec<i32>,
    /// Where each cell's first water has run to (WaterFronts, #642): per cell, 1 while it is spreading — beyond every one of its fronts its floor holds no water (Reached) — and per front how far it has run, -1 before it starts; empty, with no fronts, while no cell is spreading; and the cells spreading, ascending. Of the timeline, never in a snapshot or the digest (D5). FrontFrame takes this pose's points to the ship space the fronts are in (Faces.Framed).
    pub fronts: Option<Arc<WaterFronts>>,
    pub spreading: Vec<u8>,
    pub spread_cells: Vec<i32>,
    pub reaches: Vec<f64>,
    pub front_frame: Basis,
    /// The highest water, worked out on first asking (HighestWater).
    highest: f64,
}

impl ShipPose {
    pub fn new(
        pose_sink: f64,
        pose_trim_deg: f64,
        pose_heel_deg: f64,
        ship_to_world: Transform3D,
    ) -> Self {
        todo!()
    }

    /// The pose of a piece of her: this one, while she is whole.
    pub fn of_piece(&self, piece: i32) -> Arc<ShipPose> {
        todo!()
    }

    /// Hands every piece's pose what is the whole ship's at this tick: what has failed and fallen, the doors shut, the platforms collapsed and collapsing, the railings failed — numbered as her layout numbers them, which a piece's own layout does not (Pieces.Honour) — and the lurch.
    pub fn share_with_pieces(&self) {
        todo!()
    }

    /// Hands a pose of a reader's own, made from this one, where the fronts stand.
    pub fn share_fronts(&self, made: &Arc<ShipPose>) {
        todo!()
    }

    /// Whether the water of a cell has run to a point's x/z: true but while the cell is spreading and the point lies beyond every one of its fronts (WaterFronts).
    pub fn reached(&self, cell: i32, ship_point: Vec3) -> bool {
        todo!()
    }

    pub fn world_height(&self, ship_point: Vec3) -> f64 {
        todo!()
    }

    /// The cell a point lies in, or CellMap.None outside her — or for a pose that keeps no cells.
    pub fn cell_at(&self, ship_point: Vec3) -> i32 {
        todo!()
    }

    /// The highest any water in or around her stands in the world: no point over it is wet.
    pub fn highest_water(&mut self) -> f64 {
        todo!()
    }

    /// Whether a point is in trapped air: over the water of a cell whose air is a pocket (Q22: a head there is in a pocket, and the cold comes slower). The helper behind Surfaces' answers on the water, as WaterLevel is (D13).
    pub fn in_pocket(&self, ship_point: Vec3) -> bool {
        todo!()
    }

    /// What lights a point (ShipPower.Power): its cell's lamps' power, or — outside her, on her open decks — the sky's, as her generator's.
    pub fn lit_at(&self, ship_point: Vec3) -> i32 {
        todo!()
    }

    /// The world height of the water a point is in: its cell's, or the sea's.
    pub fn water_level(&self, ship_point: Vec3) -> f64 {
        todo!()
    }

    /// The ship-local height the water a point is in stands at over its x/z: a point there is wet below it — its cell's floor where that cell's first water has not yet run to it (Reached). Its free surface: in a cell that is full, the surface over its ceiling — the water of the cell over it, so a swimmer under a flooded hold's open top rises into the pocket over it (SH29) — or the sea's, where no cell is. Never under the ceiling of a full cell it is over, though: where the cell over that one is dry at this x/z — its water standing lower than its own floor here, as a trimmed ship's does at her high end — or the sea stands lower than her topmost cell's ceiling, the water tops at that ceiling. An answer at every attitude, for the sea outside her and the water in each of her cells alike.
    pub fn water_height(&self, ship_point: Vec3) -> f64 {
        todo!()
    }

    /// The ship-local height over a point's x/z of water standing at a world height — a cell's from Levels, or the sea's 0.
    pub fn height_of(&self, level: f64, ship_point: Vec3) -> f64 {
        todo!()
    }

    /// How far a point stands above the water under it, in world metres — its cell's, or, while that cell holds none, the water of the cell under its floor, and so on down to the sea outside her; below 0, under water. What a body sees coming for the floor it stands on.
    pub fn above_water(&self, ship_point: Vec3) -> f64 {
        todo!()
    }

    /// How far a point stands above the water there is in her now, in world metres: its cell's, or, while that cell holds none, the water of the first cell under it that holds some — infinity while every cell down to her hull is dry, the sea outside her not yet in her. Outside every cell, the sea's, as AboveWater. What a bot weighs a room by before it goes in (BotBonuses), where AboveWater is what is coming for the floor.
    pub fn above_water_held(&self, ship_point: Vec3) -> f64 {
        todo!()
    }

    /// AboveWater() of a point so high up in the world (WorldHeight), every height it reads found already (StillPoints): the cells under it down to the sea are cellsDown from one place to another (CellMap.CellsUnder), and the points of their floors under it as this pose sets them in the world floorsUp.
    pub fn above_water_seen(
        &self,
        height: f64,
        cells_down: &[i32],
        floors_up: &[Vec3],
        from: i32,
        to: i32,
    ) -> f64 {
        todo!()
    }

    /// Whether a point, so high up in the world (WorldHeight) in a cell of this pose's CellMap (CellMap.CellAt), is below the water there — its cell's, or the sea's outside her — that cell holding more than CellMap.Dry over its floor: a dry cell's water stands at its floor, and a point on it is not wet by its height's last bit — nor beyond every front of a cell its water is still running out over (Reached). The helper behind Surfaces.Wet (D13), for a point whose height and cell are found already.
    pub fn wet_at(&mut self, ship_point: Vec3, height: f64, map_cell: i32) -> bool {
        todo!()
    }

    /// The world's downward pull of a strength, in ship space: its x/z part is the deck's downhill, whichever way the ship leans.
    pub fn ship_gravity(&self, strength: f64) -> Vec3 {
        todo!()
    }

    /// The way, in the ship plane, a heel puts the deck down: toward starboard (+z) for a positive one.
    pub fn low_side(heel: f64) -> Vec2 {
        todo!()
    }

    /// The deck's combined slope, trim and heel together, in degrees.
    pub fn slope_deg(&self) -> f64 {
        todo!()
    }
}
