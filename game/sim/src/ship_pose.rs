//! Her pose at a tick: the sea is world y = 0; each cell's water level in the world at its height.

use crate::basis::Basis;
use crate::funnel_fall::FunnelFall;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::sinking::flood_cell::CellKind;
use crate::sinking::ship_power::Power;
use crate::sinking::water_fronts::WaterFronts;
use crate::transform3d::Transform3D;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::{Arc, OnceLock};

/// Nothing changes a pose once SinkSchedule hands it out: a reader wanting others makes its own.
#[derive(Clone)]
pub struct ShipPose {
    pub sink: f64,
    pub trim_deg: f64,
    pub heel_deg: f64,
    pub transform: Transform3D,
    /// World height per cell, over its ceiling when full; empty for no cells: inside is the sea's.
    pub levels: Vec<f64>,
    /// Trapped air's pressure per cell (SinkAir), metres of sea; 0 where its air is free.
    pub pockets: Vec<f64>,
    pub cells: Option<Arc<CellMap>>,
    /// ShipPower.Power per cell: 2 generator, 1 emergency, 0 dark; empty: lit throughout.
    pub lit: Vec<u8>,
    /// m³/s per opening named; the timeline's, so never in a snapshot or the digest.
    pub passages: Vec<String>,
    pub flows: Vec<f64>,
    /// How far shut, 0…1; a door not here stands open.
    pub doors_shut: IndexMap<String, f64>,
    /// SinkFailures: 1 leaking, 2 given way, for good; one not here holds as built.
    pub opened: IndexMap<String, i32>,
    /// As ShipLayout.Lifts, never stored; empty, every car stands at its top behind a shut gate.
    pub lifts: Vec<LiftPose>,
    /// Those warned of, never one still to come; `felled` those landed (FallenFunnels).
    pub falls: Vec<FunnelFall>,
    pub felled: Vec<FunnelFall>,
    /// An authored fixture's, derived from (scenario, tick), never stored: no longer surfaces.
    pub collapsed: Vec<String>,
    /// Standing, not for long.
    pub collapsing: Vec<String>,
    pub broken_railings: Vec<i32>,
    /// Signed as HeelDeg; 0 for none.
    pub lurch_warning: f64,
    /// The warning in its last `SinkSchedule::LURCH_SOON_S`, as players are told of it; else 0.
    pub lurch_soon: f64,
    /// Signed; 0 for none. Its part of the swing is already in HeelDeg.
    pub lurch: f64,
    /// `pieces[p - 1]` is piece p's; piece 0's is this pose itself. Empty while she is whole.
    pub pieces: Vec<Arc<ShipPose>>,
    pub standing: Vec<i32>,
    /// None while no cell is spreading; the timeline's, never in a snapshot or the digest.
    pub fronts: Option<Arc<WaterFronts>>,
    pub spreading: Vec<u8>,
    pub spread_cells: Vec<i32>,
    pub reaches: Vec<f64>,
    pub front_frame: Basis,
    highest: OnceLock<f64>,
}

impl ShipPose {
    /// Not parted yet: a hull that will be has its pieces' poses all match.
    pub fn is_whole(&self) -> bool {
        self.standing.len() == 1 && self.standing[0] == 0
    }

    /// The one about to come, or else the one on; 0 for none.
    pub fn lurch_felt(&self) -> f64 {
        if self.lurch_soon != 0.0 {
            self.lurch_soon
        } else {
            self.lurch
        }
    }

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
            lifts: Vec::new(),
            falls: Vec::new(),
            felled: Vec::new(),
            collapsed: Vec::new(),
            collapsing: Vec::new(),
            broken_railings: Vec::new(),
            lurch_warning: 0.0,
            lurch_soon: 0.0,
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

    pub fn of_piece(self: &Arc<Self>, piece: i32) -> Arc<ShipPose> {
        if self.pieces.is_empty() || piece == 0 {
            Arc::clone(self)
        } else {
            Arc::clone(&self.pieces[(piece - 1) as usize])
        }
    }

    pub fn share_with_pieces(&mut self) {
        let mut pieces = std::mem::take(&mut self.pieces);
        for shared in &mut pieces {
            let piece = Arc::get_mut(shared)
                .expect("a piece's pose is held by the whole ship's alone while it is built");
            piece.doors_shut = self.doors_shut.clone();
            piece.opened = self.opened.clone();
            piece.lifts = self.lifts.clone();
            piece.falls = self.falls.clone();
            piece.felled = self.felled.clone();
            piece.collapsed = self.collapsed.clone();
            piece.collapsing = self.collapsing.clone();
            piece.broken_railings = self.broken_railings.clone();
            piece.lurch_warning = self.lurch_warning;
            piece.lurch_soon = self.lurch_soon;
            piece.lurch = self.lurch;
            piece.standing = self.standing.clone();
            piece.passages = self.passages.clone();
            piece.flows = self.flows.clone();
        }

        self.pieces = pieces;
    }

    pub fn share_fronts(&self, made: &mut ShipPose) {
        made.fronts = self.fronts.clone();
        made.spreading = self.spreading.clone();
        made.spread_cells = self.spread_cells.clone();
        made.reaches = self.reaches.clone();
        made.front_frame = self.front_frame;
    }

    /// False only while the cell spreads and the point lies beyond every front (WaterFronts).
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

    pub fn cell_at(&self, ship_point: Vec3) -> i32 {
        if self.levels.is_empty() {
            return CellMap::NONE;
        }

        self.map().cell_at(ship_point)
    }

    pub fn kind_at(&self, ship_point: Vec3) -> Option<CellKind> {
        let cell = usize::try_from(self.cell_at(ship_point)).ok()?;
        Some(self.map().structure().cells[cell].kind)
    }

    /// No point over it is wet.
    pub fn highest_water(&self) -> f64 {
        *self.highest.get_or_init(|| {
            let mut highest = 0.0;
            for &level in &self.levels {
                highest = SimMath::max(highest, level);
            }

            highest
        })
    }

    /// Over the water of a pocketed cell: a head there gets the cold slower.
    pub fn in_pocket(&self, ship_point: Vec3) -> bool {
        let cell = self.cell_at(ship_point);
        if cell == CellMap::NONE || self.pockets.is_empty() || self.pockets[cell as usize] <= 0.0 {
            return false;
        }

        self.world_height(ship_point) > self.levels[cell as usize]
    }

    /// Outside her the sky lights it, as her generator would.
    pub fn lit_at(&self, ship_point: Vec3) -> i32 {
        let cell = self.cell_at(ship_point);
        if cell == CellMap::NONE || self.lit.is_empty() {
            return Power::Main as i32;
        }

        self.lit[cell as usize] as i32
    }

    pub fn water_level(&self, ship_point: Vec3) -> f64 {
        let cell = self.cell_at(ship_point);
        if cell == CellMap::NONE {
            0.0
        } else {
            self.levels[cell as usize]
        }
    }

    /// Ship-local; a full cell walks up to the one above, never under a full cell's ceiling.
    pub fn water_height(&self, ship_point: Vec3) -> f64 {
        let mut at = ship_point;
        let mut cell = self.cell_at(at);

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

    /// Ship-local height over its x/z of water standing at a world level.
    pub fn height_of(&self, level: f64, ship_point: Vec3) -> f64 {
        let basis = self.transform.basis;
        let x = ship_point.x;
        let z = ship_point.z;
        -((basis.x().y * x) + (basis.z().y * z) + self.transform.origin.y - level) / basis.y().y
    }

    /// World metres of a room's water over a point in it, below 0 over its face; None in no room.
    pub fn water_over(&self, ship_point: Vec3) -> Option<f64> {
        let cell = self.cell_at(ship_point);
        if cell == CellMap::NONE {
            return None;
        }

        let own = if self.reached(cell, ship_point) {
            self.levels[cell as usize] - self.world_height(ship_point)
        } else {
            f64::NEG_INFINITY
        };
        // Rolled past a right angle, the cell over it by her own upright lies under it.
        let upright = self.transform.basis.y().y;
        if upright <= 0.0 {
            return Some(own);
        }

        let stacked = (self.water_height(ship_point) - ship_point.y) * upright;
        Some(SimMath::max(own, stacked))
    }

    /// World metres over the first wet cell down, else the sea; below 0, under water.
    pub fn above_water(&self, ship_point: Vec3) -> f64 {
        let level = self.level_under(ship_point, self.cell_at(ship_point));
        level.map_or_else(
            || self.world_height(ship_point),
            |level| self.world_height(ship_point) - level,
        )
    }

    /// The water in the first wet cell from `cell` down, the one `ship_point` is in.
    fn level_under(&self, ship_point: Vec3, mut cell: i32) -> Option<f64> {
        let mut under = ship_point;
        while cell != CellMap::NONE {
            let cells = self.map();
            under = under.with_y(cells.floor_of(cell));
            if self.levels[cell as usize] > self.world_height(under) + CellMap::DRY {
                return Some(self.levels[cell as usize]);
            }

            under = under.with_y(under.y - CellMap::DRY);
            cell = cells.cell_at(under);
        }

        None
    }

    /// For bots: as AboveWater, but infinity inside her while all under it are dry.
    pub fn above_water_held(&self, ship_point: Vec3) -> f64 {
        self.above_water_held_in(ship_point, CellMap::NONE)
    }

    /// The same, a point in no cell read in `room_cell`, its room's.
    pub fn above_water_held_in(&self, ship_point: Vec3, room_cell: i32) -> f64 {
        let own = self.cell_at(ship_point);
        let cell = if own == CellMap::NONE { room_cell } else { own };
        if cell == CellMap::NONE {
            return self.world_height(ship_point);
        }

        self.level_under(ship_point, cell)
            .map_or(f64::INFINITY, |level| self.world_height(ship_point) - level)
    }

    /// AboveWater with every height found already (StillPoints): cells_down[from..to], floors_up.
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

    /// Surfaces.Wet's helper, height and cell found already; a dry cell wets nothing.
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

    /// In ship space: its x/z part is the deck's downhill.
    pub fn ship_gravity(&self, strength: f64) -> Vec3 {
        self.transform.basis.inverse() * Vec3::new(0.0, -strength, 0.0)
    }

    /// Starboard (+z) for a positive heel.
    pub fn low_side(heel: f64) -> Vec2 {
        Vec2::new(0.0, SimMath::sign(heel))
    }

    /// Trim and heel together.
    pub fn slope_deg(&self) -> f64 {
        SimMath::rad_to_deg(Vec3::UP.angle_to(self.transform.basis * Vec3::UP))
    }

    fn map(&self) -> &CellMap {
        self.cells
            .as_deref()
            .expect("a pose with water levels keeps her cells")
    }
}

/// Where a lift's car is at a tick, and its gates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftPose {
    pub floor: f64,
    /// The landing whose gate is not shut; every other one's is.
    pub landing: Option<usize>,
    /// How far shut that gate is.
    pub shut: f64,
}

impl LiftPose {
    /// Its gate open wide enough, or nearly, for a body to be on its way through.
    pub fn lets_through(&self) -> bool {
        self.landing.is_some() && self.shut < 0.25
    }

    pub fn gate_shut(&self, landing: usize) -> f64 {
        if self.landing == Some(landing) {
            self.shut
        } else {
            1.0
        }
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
