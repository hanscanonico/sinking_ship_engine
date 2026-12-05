//! Where her solid props stand as Surfaces was last told (SH10, #273): each an upright circle —
//! its underside's point, its radius, its height and whether its top is a lid — on a grid of
//! Cell squares over her bounds, so a question about a point looks only at the props in the
//! cells within its reach. A saloon laid with tables and chairs costs a body's step, a bot's
//! probe or a crate's contact no more than a hold of cargo. It holds nothing it is not told:
//! every prop gone until told where it stands. (In the Godot game the grid is the extension's
//! where that is loaded, to the same answers; here there is the one.)
//!
//! Ported from the C# `PropStands.cs`.

use crate::prop_state::{PropBody, PropState};
use crate::rect2::Rect2;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;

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
    pub fn new(layout: &ShipLayout, bounds: Rect2) -> Self {
        let count = layout.props.len();
        let mut radii = Vec::with_capacity(count);
        let mut heights = Vec::with_capacity(count);
        let mut solid = Vec::with_capacity(count);
        let mut lids = Vec::with_capacity(count);
        let mut widest = 0.0;
        for prop in &layout.props {
            let kind = prop
                .prop_kind()
                .expect("a prop of a layout stood on has a kind");
            radii.push(prop.radius);
            heights.push(prop.height);
            solid.push(u8::from(kind.solid));
            lids.push(u8::from(kind.solid && kind.lid));
            widest = SimMath::max(widest, prop.radius);
        }

        let columns = SimMath::max_i32(1, SimMath::ceil_to_int(bounds.size.x / Self::CELL));
        let rows = SimMath::max_i32(1, SimMath::ceil_to_int(bounds.size.y / Self::CELL));
        let cell_count = (columns * rows) as usize;
        PropStands {
            radii,
            heights,
            solid,
            lids,
            feet: vec![Vec3::ZERO; count],
            gone: vec![1; count],
            widest,
            standing_count: 0,
            marked: vec![0; count],
            origin: bounds.position,
            columns,
            rows,
            cells: vec![Vec::new(); cell_count],
            round: vec![0; cell_count],
            cell_of: vec![-1; count],
        }
    }

    pub fn count(&self) -> i32 {
        self.radii.len() as i32
    }

    /// Stands each solid prop of those given loose where it has it, and none of the others — told of every prop at once, as a tick or a bot's reading starts: one where it stood costs no more than the looking, and none is taken off unless one standing is missing.
    pub fn stand_all(&mut self, props: &[PropState]) {
        self.marked.fill(0);
        let stood = self.standing_count;
        let mut still = 0;
        for crate_ in props {
            let prop = crate_.prop as usize;
            let body = crate_.body;

            // PropState.IsLoose(), written out: every tick asks it of every prop.
            if self.solid[prop] == 0 || body == PropBody::Lost || body >= PropBody::Hung {
                continue;
            }

            self.marked[prop] = 1;
            if self.gone[prop] == 0 {
                still += 1;
                if self.feet[prop] == crate_.pos {
                    continue;
                }
            }

            self.put(crate_.prop, crate_.pos);
        }

        if still == stood {
            return;
        }

        for prop in 0..self.radii.len() {
            if self.marked[prop] == 0 {
                self.take(prop as i32);
            }
        }
    }

    /// Stands a crate where it has it, if it is loose and solid, else nowhere — told of one crate as it moves, the others as they were.
    pub fn stand(&mut self, crate_: &PropState) {
        // PropState.IsLoose(), written out.
        let loose = matches!(
            crate_.body,
            PropBody::Grounded | PropBody::Airborne | PropBody::Floating
        );
        if loose && self.solid[crate_.prop as usize] == 1 {
            self.put(crate_.prop, crate_.pos);
        } else {
            self.take(crate_.prop);
        }
    }

    /// A prop standing at a point, whatever its kind, in the cell its middle is in.
    pub fn put(&mut self, prop: i32, at: Vec3) {
        let index = prop as usize;
        self.feet[index] = at;
        if self.gone[index] == 1 {
            self.gone[index] = 0;
            self.standing_count += 1;
        }

        let cell = self.cell_at(at.x, at.z);
        if cell == self.cell_of[index] {
            return;
        }

        if self.cell_of[index] != -1 {
            let was = self.cell_of[index];
            remove_first(&mut self.cells[was as usize], prop);
            self.count_round(was, -1);
        }

        let into = &mut self.cells[cell as usize];
        let place = match into.binary_search(&prop) {
            Ok(place) | Err(place) => place,
        };
        into.insert(place, prop);
        self.count_round(cell, 1);
        self.cell_of[index] = cell;
    }

    /// Stands a prop nowhere.
    pub fn take(&mut self, prop: i32) {
        let index = prop as usize;
        if self.gone[index] == 1 {
            return;
        }

        self.gone[index] = 1;
        self.standing_count -= 1;
        let was = self.cell_of[index];
        remove_first(&mut self.cells[was as usize], prop);
        self.count_round(was, -1);
        self.cell_of[index] = -1;
    }

    /// Every prop standing nowhere.
    pub fn clear(&mut self) {
        for prop in 0..self.radii.len() {
            self.take(prop as i32);
        }
    }

    /// Every prop standing whose circle may come within a reach of the ship-plane point x, z — a box about it Slack wider, so some may not, and none a question's own rounding would find is left out — in index order; never the one excepted.
    /// C# defaults: exceptProp = -1.
    pub fn near(&self, x: f64, z: f64, reach: f64, except_prop: i32) -> Vec<i32> {
        let mut found = Vec::new();
        self.near_into(&mut found, x, z, reach, except_prop);
        found
    }

    /// Near, into a list of the asker's, emptied first: what a question asked at every step a bot probes reads with nothing made.
    /// C# defaults: exceptProp = -1.
    pub fn near_into(&self, found: &mut Vec<i32>, x: f64, z: f64, reach: f64, except_prop: i32) {
        found.clear();
        let out = reach + self.widest + Self::SLACK;
        if out <= Self::CELL - Self::SLACK {
            // CellAt(), written out: every question about a point is asked here first.
            let column = held((x - self.origin.x) / Self::CELL, self.columns - 1);
            let row = held((z - self.origin.y) / Self::CELL, self.rows - 1);
            if self.round[((row * self.columns) + column) as usize] == 0 {
                return;
            }
        }

        let from = self.cell_xz(x - out, z - out);
        let to = self.cell_xz(x + out, z + out);
        let mut cells = 0;
        for row in from.y..=to.y {
            for column in from.x..=to.x {
                let props = &self.cells[((row * self.columns) + column) as usize];
                if props.is_empty() {
                    continue;
                }

                cells += 1;
                for &prop in props {
                    let at = self.feet[prop as usize];
                    let within = self.radii[prop as usize] + reach + Self::SLACK;
                    if prop != except_prop
                        && SimMath::abs(at.x - x) <= within
                        && SimMath::abs(at.z - z) <= within
                    {
                        found.push(prop);
                    }
                }
            }
        }

        // Each cell is in index order; cells after cells are not.
        if cells > 1 {
            found.sort_unstable();
        }
    }

    /// Whether the ship-plane point x, z is within a prop's circle.
    pub fn covers(&self, prop: i32, x: f64, z: f64) -> bool {
        let at = self.feet[prop as usize];

        // Held as Godot's Vector2 holds it: a point a hair past the edge in doubles is on it.
        Vec2::new(x - at.x, z - at.z).held().length() <= self.radii[prop as usize]
    }

    /// How high a prop's top stands.
    pub fn top(&self, prop: i32) -> f64 {
        self.feet[prop as usize].y + self.heights[prop as usize]
    }

    /// Counts a prop in or out — by 1 or -1 — of a cell and the cells round it.
    fn count_round(&mut self, cell: i32, by: i32) {
        let column = cell % self.columns;
        let row = cell / self.columns;
        for near_row in SimMath::max_i32(row - 1, 0)..SimMath::min_i32(row + 2, self.rows) {
            for near_column in
                SimMath::max_i32(column - 1, 0)..SimMath::min_i32(column + 2, self.columns)
            {
                self.round[((near_row * self.columns) + near_column) as usize] += by;
            }
        }
    }

    fn cell_at(&self, x: f64, z: f64) -> i32 {
        let at = self.cell_xz(x, z);
        (at.y * self.columns) + at.x
    }

    /// The column and row of the cell the ship-plane point x, z is in, or the nearest edge cell's.
    fn cell_xz(&self, x: f64, z: f64) -> Vec2i {
        Vec2i::new(
            held((x - self.origin.x) / Self::CELL, self.columns - 1),
            held((z - self.origin.y) / Self::CELL, self.rows - 1),
        )
    }
}

/// A number's whole part held from 0 to a most: Godot's clampi(floori()), held before it is made a whole number so that one too great for 32 bits is the most all the same.
fn held(value: f64, most: i32) -> i32 {
    if value.is_nan() || value <= 0.0 {
        return 0;
    }

    if value >= most as f64 {
        most
    } else {
        SimMath::floor_to_int(value)
    }
}

/// C#'s `List.Remove`: the first of a value out, if it is there.
fn remove_first(list: &mut Vec<i32>, value: i32) {
    if let Some(at) = list.iter().position(|&item| item == value) {
        list.remove(at);
    }
}
