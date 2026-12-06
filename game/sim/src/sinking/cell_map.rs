//! Which of a ship's cells a ship point lies in (§5b.1, D6): inside the cell's box — from its
//! low corner up to, not including, its high one, so a deck's top belongs to the space over it
//! — and inside her hull there, where the box pokes outside its curve. The helper behind
//! ShipPose's water and so behind Surfaces.wet (D13): a point in no cell is outside her, in the
//! sea's water. Ship-local metres — or, framed along another of her axes as up (Faces), that
//! face's: each box turned with the frame, so its floor and ceiling are along that up.
//!
//! Ported from the C# `Sinking/CellMap.cs`.

use crate::aabb::Aabb;
use crate::basis::Basis;
use crate::sim_math::SimMath;
use crate::sinking::flood_cell::FloodCell;
use crate::sinking::hull_section::HullSection;
use crate::sinking::ship_structure::{ShipStructure, StandingSections};
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::cmp::Ordering;
use std::sync::Arc;

/// Which of a ship's cells a ship point lies in (§5b.1, D6): inside the cell's box — from its low corner up to, not including, its high one, so a deck's top belongs to the space over it — and inside her hull there, where the box pokes outside its curve. The helper behind ShipPose's water and so behind Surfaces.wet (D13): a point in no cell is outside her, in the sea's water. Ship-local metres — or, framed along another of her axes as up (Faces), that face's: each box turned with the frame, so its floor and ceiling are along that up.
pub struct CellMap {
    low: Vec<Vec3>,
    high: Vec<Vec3>,
    bounds: Aabb,
    slots: Vec<Vec<i32>>,
    /// Each slot's cells again by the band of Slot up her the point stands in: those of the slot whose boxes reach into the band, a hair over, in the same order — what CellAt tries, so a point is tried against the cells of its deck, not of every deck.
    bands: Vec<Vec<Vec<i32>>>,
    /// Per cell, 1 where its box pokes outside her hull, so a point in it is checked against her shell — but for one no further out to port or starboard than her shell stands anywhere along the box, which is inside it for sure.
    poking: Vec<u8>,
    inside_port: Vec<f64>,
    inside_starboard: Vec<f64>,
    structure: Arc<ShipStructure>,
    /// From the frame's points to ship-local ones, and whether it is any other than hers.
    to_ship: Basis,
    framed: bool,
    /// Her sections as they stood when these were made (ShipStructure.SectionsAsTheyStand).
    /// The C# map held to her sections at every call unless told they stand; here the map
    /// holds her behind an `Arc` nothing can change her through, so they always stand, and
    /// every map reads them so: the same answers, without the lock and the walk over her
    /// sections each call took, which every bot's thread queued on (#312).
    sections: StandingSections,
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

    /// A structure's cells, read in her own frame.
    pub fn new(structure: Arc<ShipStructure>) -> Self {
        Self::new_to_ship(structure, Basis::IDENTITY)
    }

    /// A structure's cells, read in her own frame, her sections found as they stand now when standing (ShipStructure.SectionsAsTheyStand): the same answers for as long as nothing changes her sections, without walking every one of them each time a point is in a cell that pokes out of her hull — most of what finding a point's cell cost her drawing, which asks it of millions of points (#312).
    /// Every map's sections stand now (the field's note), so `standing` changes nothing.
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

    /// The cells ShipPose.above_water looks down through from a ship point, in order: the one it lies in, the one under that one's floor, and so on down to the sea outside her. Geometry alone, whatever water they hold: a point that never moves in her has them found once (ShipPose.above_water_through). Each is the one CellAt finds there: only the height changes on the way down, so the cells whose boxes the point's column runs through are picked out once, in CellAt's order, and — in her own frame, where the column's x is the ship's — its hull section looked up once.
    pub fn cells_under(&self, ship_point: Vec3) -> Vec<i32> {
        let mut chain = Vec::new();
        let from = self.bounds.position;
        let to = self.bounds.end();
        if ship_point.x < from.x || ship_point.x >= to.x {
            return chain;
        }

        if ship_point.z < from.z || ship_point.z >= to.z {
            return chain;
        }

        let mut column = Vec::new();
        let slot = SimMath::min_i32(
            SimMath::floor_to_int((ship_point.x - from.x) / Self::SLOT),
            self.slots.len() as i32 - 1,
        );
        for &index in &self.slots[slot as usize] {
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
            for &index in &column {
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

        chain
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
