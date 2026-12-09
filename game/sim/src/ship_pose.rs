//! Where the ship stands in the world at one tick, and the water in and around her. The sea is
//! the world plane y = 0; each cell's water is level in the world at its own height.

use crate::basis::Basis;
use crate::funnel_fall::FunnelFall;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::sinking::ship_power::Power;
use crate::sinking::water_fronts::WaterFronts;
use crate::transform3d::Transform3D;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::{Arc, OnceLock};

/// Where the ship stands in the world at one tick, and the water in and around her. A value:
/// nothing changes a pose once SinkSchedule hands it out, so a reader wanting other values
/// makes a pose of its own.
#[derive(Clone)]
pub struct ShipPose {
    pub sink: f64,
    pub trim_deg: f64,
    pub heel_deg: f64,
    pub transform: Transform3D,
    /// Per cell of Cells, in her cells' order, the world height its water stands at — over its ceiling once it is full, as the push of the water behind it does. Empty for a ship without cells or an authored fixture: inside her the water is then the sea's.
    pub levels: Vec<f64>,
    /// Per cell, as Levels is, the pressure of the air trapped in it — its pocket (SinkAir) — in metres of sea over nothing, or 0 where its air is free. Empty where Levels is.
    pub pockets: Vec<f64>,
    pub cells: Option<Arc<CellMap>>,
    /// Per cell, as Levels is, what lights it (ShipPower.Power): 2 her generator, 1 her emergency power, 0 nothing — dark. Empty where Levels is: lit throughout, as before the physics.
    pub lit: Vec<u8>,
    /// How fast water passes each opening at this tick, m³/s either way, in the order of these
    /// names; empty before the hit. The timeline's, so never in a snapshot or the digest.
    pub passages: Vec<String>,
    pub flows: Vec<f64>,
    /// The watertight doors the ship is shutting or has shut, by name: how far shut, 0…1. A door not here stands open.
    pub doors_shut: IndexMap<String, f64>,
    /// What has failed (SinkFailures), by name — an opening, or a watertight wall's panel: 1 leaking, 2 given way, for good. One not here holds as it was built.
    pub opened: IndexMap<String, i32>,
    /// Her funnels' falls (FunnelFall) by this tick: those warned of — creaking, falling or down — never one still to come; and of them those that have landed, lying where they fell (FallenFunnels).
    pub falls: Vec<FunnelFall>,
    pub felled: Vec<FunnelFall>,
    /// What an authored fixture's events have done by this tick, and what they telegraph now — derived from (scenario, tick) like the rest of the pose, never stored. The platforms, by name, that have collapsed: no longer surfaces.
    pub collapsed: Vec<String>,
    /// The platforms, by name, whose collapse is telegraphed now: standing, not for long.
    pub collapsing: Vec<String>,
    /// The layout's railings, by index, that have failed.
    pub broken_railings: Vec<i32>,
    /// The heel the lurch telegraphed now will swing by, signed as HeelDeg; 0 for none.
    pub lurch_warning: f64,
    /// The heel the lurch under way swings by at its height, signed; 0 for none. Its part of the swing is already in HeelDeg.
    pub lurch: f64,
    /// A hull that breaks: the poses of the pieces after the first, `pieces[p - 1]` piece p's;
    /// piece 0's is this pose itself (`of_piece`). Empty while she is whole.
    pub pieces: Vec<Arc<ShipPose>>,
    pub standing: Vec<i32>,
    /// Where each cell's first water has run to (WaterFronts); `None` while no cell is spreading.
    /// The timeline's, never in a snapshot or the digest.
    pub fronts: Option<Arc<WaterFronts>>,
    pub spreading: Vec<u8>,
    pub spread_cells: Vec<i32>,
    pub reaches: Vec<f64>,
    pub front_frame: Basis,
    /// The highest water, worked out on first asking (HighestWater).
    highest: OnceLock<f64>,
}

impl ShipPose {
    pub fn new(
        pose_sink: f64,
        pose_trim_deg: f64,
        pose_heel_deg: f64,
        ship_to_world: Transform3D,
    ) -> Self {
        ShipPose {
            sink: pose_sink,
            trim_deg: pose_trim_deg,
            heel_deg: pose_heel_deg,
            transform: ship_to_world,
            levels: Vec::new(),
            pockets: Vec::new(),
            cells: None,
            lit: Vec::new(),
            passages: Vec::new(),
            flows: Vec::new(),
            doors_shut: IndexMap::new(),
            opened: IndexMap::new(),
            falls: Vec::new(),
            felled: Vec::new(),
            collapsed: Vec::new(),
            collapsing: Vec::new(),
            broken_railings: Vec::new(),
            lurch_warning: 0.0,
            lurch: 0.0,
            pieces: Vec::new(),
            standing: vec![0],
            fronts: None,
            spreading: Vec::new(),
            spread_cells: Vec::new(),
            reaches: Vec::new(),
            front_frame: Basis::IDENTITY,
            highest: OnceLock::new(),
        }
    }

    /// The pose of a piece of her: this one, while she is whole — and for her first piece,
    /// which this pose is (`pieces`).
    pub fn of_piece(self: &Arc<Self>, piece: i32) -> Arc<ShipPose> {
        if self.pieces.is_empty() || piece == 0 {
            Arc::clone(self)
        } else {
            Arc::clone(&self.pieces[(piece - 1) as usize])
        }
    }

    /// Hands every piece's pose what is the whole ship's at this tick, numbered as her layout
    /// numbers it: what has failed and fallen, the doors shut, the collapses and the lurch.
    pub fn share_with_pieces(&mut self) {
        let mut pieces = std::mem::take(&mut self.pieces);
        for shared in &mut pieces {
            let piece = Arc::get_mut(shared)
                .expect("a piece's pose is held by the whole ship's alone while it is built");
            piece.doors_shut = self.doors_shut.clone();
            piece.opened = self.opened.clone();
            piece.falls = self.falls.clone();
            piece.felled = self.felled.clone();
            piece.collapsed = self.collapsed.clone();
            piece.collapsing = self.collapsing.clone();
            piece.broken_railings = self.broken_railings.clone();
            piece.lurch_warning = self.lurch_warning;
            piece.lurch = self.lurch;
            piece.standing = self.standing.clone();
            piece.passages = self.passages.clone();
            piece.flows = self.flows.clone();
        }

        self.pieces = pieces;
    }

    /// Hands a pose of a reader's own, made from this one, where the fronts stand.
    pub fn share_fronts(&self, made: &mut ShipPose) {
        made.fronts = self.fronts.clone();
        made.spreading = self.spreading.clone();
        made.spread_cells = self.spread_cells.clone();
        made.reaches = self.reaches.clone();
        made.front_frame = self.front_frame;
    }

    /// Whether the water of a cell has run to a point's x/z: true but while the cell is spreading and the point lies beyond every one of its fronts (WaterFronts).
    pub fn reached(&self, cell: i32, ship_point: Vec3) -> bool {
        if self.spreading.is_empty() || self.spreading[cell as usize] == 0 {
            return true;
        }

        let at = self.front_frame * ship_point;
        self.fronts
            .as_ref()
            .expect("a pose whose water is spreading has its fronts")
            .within(cell, at.x, at.z, &self.reaches)
    }

    pub fn world_height(&self, ship_point: Vec3) -> f64 {
        (self.transform * ship_point).y
    }

    /// The cell a point lies in, or CellMap.None outside her — or for a pose that keeps no cells.
    pub fn cell_at(&self, ship_point: Vec3) -> i32 {
        if self.levels.is_empty() {
            return CellMap::NONE;
        }

        self.map().cell_at(ship_point)
    }

    /// The highest any water in or around her stands in the world: no point over it is wet.
    /// Worked out on first asking and kept, as the levels never change once the pose is
    /// handed out.
    pub fn highest_water(&self) -> f64 {
        *self.highest.get_or_init(|| {
            let mut highest = 0.0;
            for &level in &self.levels {
                highest = SimMath::max(highest, level);
            }

            highest
        })
    }

    /// Whether a point is in trapped air: over the water of a cell whose air is a pocket (a head there is in a pocket, and the cold comes slower). The helper behind Surfaces' answers on the water, as WaterLevel is.
    pub fn in_pocket(&self, ship_point: Vec3) -> bool {
        let cell = self.cell_at(ship_point);
        if cell == CellMap::NONE || self.pockets.is_empty() || self.pockets[cell as usize] <= 0.0 {
            return false;
        }

        self.world_height(ship_point) > self.levels[cell as usize]
    }

    /// What lights a point (ShipPower.Power): its cell's lamps' power, or — outside her, on her open decks — the sky's, as her generator's.
    pub fn lit_at(&self, ship_point: Vec3) -> i32 {
        let cell = self.cell_at(ship_point);
        if cell == CellMap::NONE || self.lit.is_empty() {
            return Power::Main as i32;
        }

        self.lit[cell as usize] as i32
    }

    /// The world height of the water a point is in: its cell's, or the sea's.
    pub fn water_level(&self, ship_point: Vec3) -> f64 {
        let cell = self.cell_at(ship_point);
        if cell == CellMap::NONE {
            0.0
        } else {
            self.levels[cell as usize]
        }
    }

    /// The ship-local height of the water a point is in, over its x/z: its cell's (the floor where
    /// its first water has not reached), the cell's above when full, or the sea's outside her. It
    /// tops at a full cell's ceiling where the water above stands lower.
    pub fn water_height(&self, ship_point: Vec3) -> f64 {
        let mut at = ship_point;
        let mut cell = self.cell_at(at);

        // The ceiling of the last full cell walked up through: -INF before any, which
        // leaves every answer as it is.
        let mut full_to = f64::NEG_INFINITY;
        while cell != CellMap::NONE {
            let cells = self.map();
            at = at.with_y(cells.ceiling_of(cell));
            if self.levels[cell as usize] < self.world_height(at) {
                if !self.reached(cell, ship_point) {
                    return SimMath::max(cells.floor_of(cell), full_to);
                }

                return SimMath::max(
                    self.height_of(self.levels[cell as usize], ship_point),
                    full_to,
                );
            }

            full_to = at.y;
            cell = cells.cell_at(at);
        }

        SimMath::max(self.height_of(0.0, ship_point), full_to)
    }

    /// The ship-local height over a point's x/z of water standing at a world height — a cell's from Levels, or the sea's 0.
    pub fn height_of(&self, level: f64, ship_point: Vec3) -> f64 {
        let basis = self.transform.basis;
        let x = ship_point.x;
        let z = ship_point.z;
        -((basis.x().y * x) + (basis.z().y * z) + self.transform.origin.y - level) / basis.y().y
    }

    /// How far a point stands above the water under it, in world metres — its cell's, or, while that cell holds none, the water of the cell under its floor, and so on down to the sea outside her; below 0, under water. What a body sees coming for the floor it stands on.
    pub fn above_water(&self, ship_point: Vec3) -> f64 {
        let mut under = ship_point;
        let mut cell = self.cell_at(under);
        while cell != CellMap::NONE {
            let cells = self.map();
            under = under.with_y(cells.floor_of(cell));
            if self.levels[cell as usize] > self.world_height(under) + CellMap::DRY {
                return self.world_height(ship_point) - self.levels[cell as usize];
            }

            under = under.with_y(under.y - CellMap::DRY);
            cell = cells.cell_at(under);
        }

        self.world_height(ship_point)
    }

    /// How far a point stands above the water in her now, in world metres: its cell's, else the
    /// first wet cell's under it, infinity while all are dry; outside her, the sea's. For bots.
    pub fn above_water_held(&self, ship_point: Vec3) -> f64 {
        let mut under = ship_point;
        let mut cell = self.cell_at(under);
        if cell == CellMap::NONE {
            return self.world_height(ship_point);
        }

        while cell != CellMap::NONE {
            let cells = self.map();
            under = under.with_y(cells.floor_of(cell));
            if self.levels[cell as usize] > self.world_height(under) + CellMap::DRY {
                return self.world_height(ship_point) - self.levels[cell as usize];
            }

            under = under.with_y(under.y - CellMap::DRY);
            cell = cells.cell_at(under);
        }

        f64::INFINITY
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
        if self.levels.is_empty() {
            return height;
        }

        for at in from..to {
            let cell = cells_down[at as usize];
            if self.levels[cell as usize] > floors_up[at as usize].y + CellMap::DRY {
                return height - self.levels[cell as usize];
            }
        }

        height
    }

    /// Whether a point at a world height in a cell of this pose's CellMap is below the water there;
    /// a dry cell (CellMap.Dry) wets nothing. Surfaces.Wet's helper, height and cell found already.
    pub fn wet_at(&self, ship_point: Vec3, height: f64, map_cell: i32) -> bool {
        if height >= self.highest_water() {
            return false;
        }

        // A pose that keeps no cells has her inside the sea's water, as CellAt says.
        let cell = if self.levels.is_empty() {
            CellMap::NONE
        } else {
            map_cell
        };
        let level = if cell == CellMap::NONE {
            0.0
        } else {
            self.levels[cell as usize]
        };
        if height >= level {
            return false;
        }

        if cell == CellMap::NONE {
            return true;
        }

        let floor = Vec3::new(ship_point.x, self.map().floor_of(cell), ship_point.z);
        level > self.world_height(floor) + CellMap::DRY && self.reached(cell, ship_point)
    }

    /// The world's downward pull of a strength, in ship space: its x/z part is the deck's downhill, whichever way the ship leans.
    pub fn ship_gravity(&self, strength: f64) -> Vec3 {
        self.transform.basis.inverse() * Vec3::new(0.0, -strength, 0.0)
    }

    /// The way, in the ship plane, a heel puts the deck down: toward starboard (+z) for a positive one.
    pub fn low_side(heel: f64) -> Vec2 {
        Vec2::new(0.0, SimMath::sign(heel))
    }

    /// The deck's combined slope, trim and heel together, in degrees.
    pub fn slope_deg(&self) -> f64 {
        SimMath::rad_to_deg(Vec3::UP.angle_to(self.transform.basis * Vec3::UP))
    }

    /// The cells of a pose that keeps levels (C#'s `Cells!`).
    fn map(&self) -> &CellMap {
        self.cells
            .as_deref()
            .expect("a pose with water levels keeps her cells")
    }
}

#[cfg(test)]
mod tests {
    use super::ShipPose;
    use crate::basis::Basis;
    use crate::transform3d::Transform3D;
    use crate::vec3::Vec3;
    use std::sync::Arc;

    fn sunk(by: f64) -> ShipPose {
        ShipPose::new(
            by,
            0.0,
            0.0,
            Transform3D::new(Basis::IDENTITY, Vec3::new(0.0, -by, 0.0)),
        )
    }

    #[test]
    fn a_pose_without_cells_has_her_in_the_sea() {
        let pose = sunk(2.0);
        let deck = Vec3::new(3.0, 5.0, 1.0);
        assert_eq!(pose.world_height(deck), 3.0);
        assert_eq!(pose.water_level(deck), 0.0);
        assert_eq!(pose.water_height(deck), 2.0);
        assert_eq!(pose.above_water(deck), 3.0);
        assert_eq!(pose.above_water_held(deck), 3.0);
        assert_eq!(pose.highest_water(), 0.0);
        assert!(!pose.wet_at(deck, 3.0, -1));
        assert!(pose.wet_at(Vec3::new(0.0, 1.0, 0.0), -1.0, -1));
        assert_eq!(pose.lit_at(deck), 2);
        assert!(!pose.in_pocket(deck));
        assert_eq!(pose.slope_deg(), 0.0);
        assert_eq!(pose.ship_gravity(9.8), Vec3::new(0.0, -9.8, 0.0));
    }

    #[test]
    fn a_whole_ship_is_her_only_piece() {
        let pose = Arc::new(sunk(0.0));
        assert!(Arc::ptr_eq(&pose.of_piece(0), &pose));
        assert!(Arc::ptr_eq(&pose.of_piece(3), &pose));
    }

    #[test]
    fn a_broken_ship_shares_her_tick_with_her_pieces() {
        let mut pose = sunk(1.0);
        pose.pieces.push(Arc::new(sunk(4.0)));
        pose.standing = vec![0, 1];
        pose.collapsed.push("deck".to_string());
        pose.lurch = 2.0;
        pose.share_with_pieces();
        let pose = Arc::new(pose);
        let aft = pose.of_piece(1);
        assert_eq!(aft.sink, 4.0);
        assert_eq!(aft.standing, vec![0, 1]);
        assert_eq!(aft.collapsed, vec!["deck".to_string()]);
        assert_eq!(aft.lurch, 2.0);
        assert!(Arc::ptr_eq(&pose.of_piece(0), &pose));
    }
}
