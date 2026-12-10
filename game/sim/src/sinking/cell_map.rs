//! Which of a ship's cells a ship point lies in: inside the cell's box (low corner included,
//! high one not, so a deck's top belongs to the space over it) and inside her hull there.
//! A point in no cell is in the sea. Ship-local metres, or a face's frame (Faces).

use crate::aabb::Aabb;
use crate::basis::Basis;
use crate::sim_math::SimMath;
use crate::sinking::flood_cell::FloodCell;
use crate::sinking::hull_section::HullSection;
use crate::sinking::ship_structure::{ShipStructure, StandingSections};
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::cmp::Ordering;
use std::sync::{Arc, OnceLock};

/// Which of a ship's cells a ship point lies in: inside the cell's box (high corner excluded)
/// and inside her hull there. A point in no cell is in the sea. Ship-local metres.
pub struct CellMap {
    low: Vec<Vec3>,
    high: Vec<Vec3>,
    bounds: Aabb,
    slots: Vec<Vec<i32>>,
    /// Each slot's cells again by the band of Slot up her the point stands in: those of the slot whose boxes reach into the band, a hair over, in the same order — what CellAt tries, so a point is tried against the cells of its deck, not of every deck.
    bands: Vec<Vec<Vec<i32>>>,
    /// Each slot's cells again by the slot across her (z) a point stands in, slot after slot: those whose boxes reach into it, a hair over, in the same order — what CellsUnder tries. Made the first time a chain is asked (`squares`).
    squares: OnceLock<Squares>,
    /// Per cell, 1 where its box pokes outside her hull, so a point in it is checked against her shell — but for one no further out to port or starboard than her shell stands anywhere along the box, which is inside it for sure.
    poking: Vec<u8>,
    inside_port: Vec<f64>,
    inside_starboard: Vec<f64>,
    structure: Arc<ShipStructure>,
    /// From the frame's points to ship-local ones, and whether it is any other than hers.
    to_ship: Basis,
    framed: bool,
    /// Her sections as they stood when these were made (ShipStructure.SectionsAsTheyStand).
    /// They always stand: the map holds her behind an `Arc` nothing can change her through,
    /// so no lock is taken per call, which every bot's thread would queue on.
    sections: StandingSections,
}

/// A map's slots cut again across her (CellMap's `squares`): how many across, and per slot along
/// and across, slot after slot, its cells.
struct Squares {
    across: i32,
    cells: Vec<Vec<i32>>,
}

impl CellMap {
    pub const NONE: i32 = -1;

    /// Water this shallow over a cell's floor, in metres, is none: the cell is dry.
    pub const DRY: f64 = 0.01;

    /// How long a slot along her is, in metres: a point is tried only against the cells whose boxes reach into its slot, in her cells' order, past a box round them all.
    pub const SLOT: f64 = 1.0;

    /// How far past a band a box is counted into it: more than a subtraction rounds by.
    const BAND_SLACK: f64 = 0.01;

    /// The structure whose cells these are.
    pub fn structure(&self) -> Arc<ShipStructure> {
        self.structure.clone()
    }

    /// Whether two maps answer alike: one, or made of one structure for one frame, all a map is
    /// made of (new_to_ship) — as two bots' Faces frame her cells each.
    pub fn same(a: &Arc<CellMap>, b: &Arc<CellMap>) -> bool {
        Arc::ptr_eq(a, b) || (Arc::ptr_eq(&a.structure, &b.structure) && a.to_ship == b.to_ship)
    }

    /// A structure's cells, read in her own frame.
    pub fn new(structure: Arc<ShipStructure>) -> Self {
        Self::new_to_ship(structure, Basis::IDENTITY)
    }

    /// A structure's cells, read in her own frame. Every map's sections stand now (the field's
    /// note), so `standing` changes nothing.
    pub fn new_standing(structure: Arc<ShipStructure>, _standing: bool) -> Self {
        Self::new_to_ship(structure, Basis::IDENTITY)
    }

    /// A structure's cells, read in the frame a basis takes to ship space.
    pub fn new_to_ship(structure: Arc<ShipStructure>, to_ship: Basis) -> Self {
        let mut made = CellMap {
            low: Vec::new(),
            high: Vec::new(),
            bounds: Aabb::default(),
            slots: Vec::new(),
            bands: Vec::new(),
            squares: OnceLock::new(),
            poking: Vec::new(),
            inside_port: Vec::new(),
            inside_starboard: Vec::new(),
            framed: to_ship != Basis::IDENTITY,
            to_ship,
            sections: structure.standing_sections(),
            structure: structure.clone(),
        };
        let to_frame = to_ship.transposed();
        for cell in &structure.cells {
            let a = to_frame * cell.low;
            let b = to_frame * cell.high;
            let low = a.min(b);
            let high = a.max(b);
            made.low.push(low);
            made.high.push(high);
            made.poking.push(u8::from(cell.shape < 1.0));
            let held = Aabb::new(low, high - low);
            made.bounds = if made.low.len() == 1 {
                held
            } else {
                made.bounds.merge(held)
            };
            made.inside_port.push(made.surely_inside(cell, -1));
            made.inside_starboard.push(made.surely_inside(cell, 1));
        }

        let slots = SimMath::ceil_to_int(made.bounds.size.x / Self::SLOT);
        for slot in 0..slots {
            let from = made.bounds.position.x + (f64::from(slot) * Self::SLOT);
            let mut reaching = Vec::new();
            for index in 0..made.low.len() {
                if made.low[index].x < from + Self::SLOT && made.high[index].x > from {
                    reaching.push(index as i32);
                }
            }

            let bands = SimMath::max_i32(SimMath::ceil_to_int(made.bounds.size.y / Self::SLOT), 1);
            let mut banded = Vec::with_capacity(bands as usize);
            for band in 0..bands {
                let bottom = made.bounds.position.y + (f64::from(band) * Self::SLOT);
                let mut into = Vec::new();
                for &index in &reaching {
                    let at = index as usize;
                    if made.low[at].y < bottom + Self::SLOT + Self::BAND_SLACK
                        && made.high[at].y > bottom - Self::BAND_SLACK
                    {
                        into.push(index);
                    }
                }

                banded.push(into);
            }

            made.slots.push(reaching);
            made.bands.push(banded);
        }

        made
    }

    /// How many cells there are.
    pub fn count(&self) -> i32 {
        self.low.len() as i32
    }

    /// The index of the cell a ship point lies in, or None outside every one.
    pub fn cell_at(&self, ship_point: Vec3) -> i32 {
        let from = self.bounds.position;
        let to = self.bounds.end();
        if ship_point.x < from.x || ship_point.x >= to.x || ship_point.y < from.y {
            return Self::NONE;
        }

        if ship_point.y >= to.y || ship_point.z < from.z || ship_point.z >= to.z {
            return Self::NONE;
        }

        let slot = SimMath::min_i32(
            SimMath::floor_to_int((ship_point.x - from.x) / Self::SLOT),
            self.slots.len() as i32 - 1,
        );
        let banded = &self.bands[slot as usize];
        let band = SimMath::min_i32(
            SimMath::floor_to_int((ship_point.y - from.y) / Self::SLOT),
            banded.len() as i32 - 1,
        );
        for &index in &banded[band as usize] {
            let at = index as usize;
            let low = self.low[at];
            let high = self.high[at];
            if ship_point.x < low.x || ship_point.x >= high.x {
                continue;
            }

            if ship_point.y < low.y || ship_point.y >= high.y {
                continue;
            }

            if ship_point.z < low.z || ship_point.z >= high.z {
                continue;
            }

            if self.poking[at] == 1 {
                let ship = if self.framed {
                    self.to_ship * ship_point
                } else {
                    ship_point
                };
                let inside = if ship.z >= 0.0 {
                    self.inside_starboard[at]
                } else {
                    self.inside_port[at]
                };
                if SimMath::abs(ship.z) > inside && !self.in_hull(ship) {
                    continue;
                }
            }

            return index;
        }

        Self::NONE
    }

    /// The cells ShipPose.above_water looks down through from a ship point, in order: the one it
    /// lies in, the one under its floor, and so on down to the sea. Geometry alone, so a point
    /// that never moves in her has them found once; each is the one CellAt finds there.
    pub fn cells_under(&self, ship_point: Vec3) -> Vec<i32> {
        let mut chain = Vec::new();
        self.cells_under_into(ship_point, &mut Vec::new(), &mut chain);
        chain
    }

    /// CellsUnder(), its cells added to a chain: for a caller that asks of points by the hundred
    /// thousand (StillPoints), which keeps one list of them all and lends `column` to each.
    pub fn cells_under_into(&self, ship_point: Vec3, column: &mut Vec<i32>, chain: &mut Vec<i32>) {
        let from = self.bounds.position;
        let to = self.bounds.end();
        if ship_point.x < from.x || ship_point.x >= to.x {
            return;
        }

        if ship_point.z < from.z || ship_point.z >= to.z {
            return;
        }

        column.clear();
        let slot = SimMath::min_i32(
            SimMath::floor_to_int((ship_point.x - from.x) / Self::SLOT),
            self.slots.len() as i32 - 1,
        );
        let squares = self.squares();
        let across = SimMath::min_i32(
            SimMath::floor_to_int((ship_point.z - from.z) / Self::SLOT),
            squares.across - 1,
        );
        for &index in &squares.cells[((slot * squares.across) + across) as usize] {
            let low = self.low[index as usize];
            let high = self.high[index as usize];
            if ship_point.x < low.x || ship_point.x >= high.x {
                continue;
            }

            if ship_point.z < low.z || ship_point.z >= high.z {
                continue;
            }

            column.push(index);
        }

        let mut section: Option<&HullSection> = None;
        let mut sought = false;
        let mut under = ship_point;
        let mut cell = 0;
        while cell != Self::NONE {
            cell = Self::NONE;
            for &index in column.iter() {
                let at = index as usize;
                if under.y < self.low[at].y || under.y >= self.high[at].y {
                    continue;
                }

                if self.poking[at] == 1 {
                    let ship = if self.framed {
                        self.to_ship * under
                    } else {
                        under
                    };
                    let inside = if ship.z >= 0.0 {
                        self.inside_starboard[at]
                    } else {
                        self.inside_port[at]
                    };
                    if SimMath::abs(ship.z) > inside {
                        if self.framed {
                            if !self.in_hull(ship) {
                                continue;
                            }
                        } else {
                            if !sought {
                                section = self.section_at(ship.x);
                                sought = true;
                            }

                            if !in_section(section, ship) {
                                continue;
                            }
                        }
                    }
                }

                cell = index;
                break;
            }

            if cell != Self::NONE {
                chain.push(cell);
                under = under.with_y(self.floor_of(cell));
                under = under.with_y(under.y - Self::DRY);
            }
        }
    }

    /// Each slot's cells by the slot across her (the field's note), made once. A slot along her
    /// holds every cell of her breadth and depth there: a chain tried against them all, point
    /// after point, was most of a frame's first reading (ADR 0084).
    fn squares(&self) -> &Squares {
        self.squares.get_or_init(|| {
            let from = self.bounds.position.z;
            let across = SimMath::max_i32(SimMath::ceil_to_int(self.bounds.size.z / Self::SLOT), 1);
            let mut cells = Vec::with_capacity(self.slots.len() * across as usize);
            for reaching in &self.slots {
                for square in 0..across {
                    let near = from + (f64::from(square) * Self::SLOT);
                    let mut into = Vec::new();
                    for &index in reaching {
                        let at = index as usize;
                        if self.low[at].z < near + Self::SLOT + Self::BAND_SLACK
                            && self.high[at].z > near - Self::BAND_SLACK
                        {
                            into.push(index);
                        }
                    }

                    cells.push(into);
                }
            }

            Squares { across, cells }
        })
    }

    /// The height of a cell's floor, and of its ceiling.
    pub fn floor_of(&self, cell: i32) -> f64 {
        self.low[cell as usize].y
    }

    pub fn ceiling_of(&self, cell: i32) -> f64 {
        self.high[cell as usize].y
    }

    /// These cells framed with a basis taking the frame's points to ship space.
    pub fn framed(&self, to_ship: Basis) -> Arc<CellMap> {
        Arc::new(CellMap::new_to_ship(self.structure.clone(), to_ship))
    }

    /// A cell's box.
    pub fn box_of(&self, cell: i32) -> Aabb {
        let at = cell as usize;
        Aabb::new(self.low[at], self.high[at] - self.low[at])
    }

    /// How far out from her centreline a point of the cell is surely inside her on a side,
    /// infinite for a cell that does not poke out, -infinite where the hull leaves it
    /// somewhere.
    fn surely_inside(&self, cell: &FloodCell, side: i32) -> f64 {
        if cell.shape >= 1.0 {
            return f64::INFINITY;
        }

        let mut least = f64::INFINITY;
        let mut spans = Vec::new();
        for section in &self.structure.sections {
            let half = section.length * 0.5;
            if section.x + half <= cell.low.x || section.x - half >= cell.high.x {
                continue;
            }

            spans.push(Vec2::new(section.x - half, section.x + half));
            let mut heights = vec![cell.low.y, cell.high.y];
            for corner in &section.outline {
                if corner.y > cell.low.y && corner.y < cell.high.y {
                    heights.push(corner.y);
                }
            }

            for height in heights {
                let shell = section.shell_at(height, side);
                if shell.is_nan() {
                    return f64::NEG_INFINITY;
                }

                least = SimMath::min(least, shell * f64::from(side));
            }
        }

        // Somewhere along the box no section stands: outside her there.
        spans.sort_by(compare_spans);
        let mut reached = cell.low.x;
        for span in spans {
            if span.x > reached {
                return f64::NEG_INFINITY;
            }

            reached = SimMath::max(reached, span.y);
        }

        if reached >= cell.high.x {
            least
        } else {
            f64::NEG_INFINITY
        }
    }

    fn section_at(&self, x: f64) -> Option<&HullSection> {
        self.sections.at(x)
    }

    fn in_hull(&self, ship_point: Vec3) -> bool {
        in_section(self.section_at(ship_point.x), ship_point)
    }
}

/// C#'s double.CompareTo: NaN first, then by value.
fn compare_doubles(a: f64, b: f64) -> Ordering {
    match a.partial_cmp(&b) {
        Some(order) => order,
        None if a.is_nan() && b.is_nan() => Ordering::Equal,
        None if a.is_nan() => Ordering::Less,
        None => Ordering::Greater,
    }
}

fn compare_spans(a: &Vec2, b: &Vec2) -> Ordering {
    compare_doubles(a.x, b.x).then_with(|| compare_doubles(a.y, b.y))
}

fn in_section(section: Option<&HullSection>, ship_point: Vec3) -> bool {
    let Some(section) = section else {
        return false;
    };
    let side = if ship_point.z >= 0.0 { 1 } else { -1 };
    let shell = section.shell_at(ship_point.y, side);
    !shell.is_nan() && ship_point.z * f64::from(side) <= shell * f64::from(side)
}
