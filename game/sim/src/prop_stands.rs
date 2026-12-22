//! Her solid props on a grid, so a point's question looks only at those within its reach.

use crate::plane_shapes::PlaneShapes;
use crate::prop_state::{PropBody, PropState};
use crate::rect2::Rect2;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::surfaces::Contact;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;

#[derive(Clone, Debug)]
pub struct PropStands {
    pub radii: Vec<f64>,
    /// A box's inner half along her x and z (ShipProp.half); zero for a circle.
    pub halves: Vec<Vec2>,
    pub heights: Vec<f64>,
    /// Per prop, its inner half and height upright, fallen along her x, and along her z.
    shapes: Vec<[(Vec2, f64); 3]>,
    pub solid: Vec<u8>,
    /// 1 for a solid prop whose top is a lid (PropKind.Lid).
    pub lids: Vec<u8>,
    pub feet: Vec<Vec3>,
    /// 1 while it stands nowhere: lost, held, hung, never solid or never told.
    pub gone: Vec<u8>,
    /// How far a prop reaches out of the cell its middle is in.
    widest: f64,
    standing_count: i32,
    marked: Vec<u8>,
    origin: Vec2,
    columns: i32,
    rows: i32,
    /// Per cell, its props in index order.
    cells: Vec<Vec<i32>>,
    /// Per cell, the props in it and its neighbours: none answers at once.
    round: Vec<i32>,
    cell_of: Vec<i32>,
}

impl PropStands {
    /// Metres: a laid table and its chairs to a few cells.
    pub const CELL: f64 = 2.0;

    /// Metres: past any rounding of a point's distance, single or double, at her size.
    pub const SLACK: f64 = 0.001;

    /// Every prop gone; a point off the grid counts as in its nearest edge cell.
    pub fn new(layout: &ShipLayout, bounds: Rect2) -> Self {
        let count = layout.props.len();
        let mut radii = Vec::with_capacity(count);
        let mut halves = Vec::with_capacity(count);
        let mut heights = Vec::with_capacity(count);
        let mut shapes = Vec::with_capacity(count);
        let mut solid = Vec::with_capacity(count);
        let mut lids = Vec::with_capacity(count);
        let mut widest = 0.0;
        for prop in &layout.props {
            let kind = prop
                .prop_kind()
                .expect("a prop of a layout stood on has a kind");
            radii.push(prop.radius);
            halves.push(prop.half);
            heights.push(prop.height);
            shapes.push([prop.laid(0), prop.laid(1), prop.laid(3)]);
            solid.push(u8::from(kind.solid));
            lids.push(u8::from(kind.solid && kind.lid));
            widest = SimMath::max(widest, prop.reach());
            if prop.lying(0) > 0.0 || prop.lying(1) > 0.0 {
                widest = SimMath::max(widest, prop.height * 0.5);
            }
        }

        let columns = SimMath::max_i32(1, SimMath::ceil_to_int(bounds.size.x / Self::CELL));
        let rows = SimMath::max_i32(1, SimMath::ceil_to_int(bounds.size.y / Self::CELL));
        let cell_count = (columns * rows) as usize;
        PropStands {
            radii,
            halves,
            heights,
            shapes,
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

    /// Told of every prop at once; none is taken off unless one standing is missing.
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
            self.shape(crate_);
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

    pub fn stand(&mut self, crate_: &PropState) {
        // PropState.IsLoose(), written out.
        let loose = matches!(
            crate_.body,
            PropBody::Grounded | PropBody::Airborne | PropBody::Floating
        );
        if loose && self.solid[crate_.prop as usize] == 1 {
            self.shape(crate_);
            self.put(crate_.prop, crate_.pos);
        } else {
            self.take(crate_.prop);
        }
    }

    /// Fallen over, its box is the one it lies in (ADR 0302).
    pub fn shape(&mut self, crate_: &PropState) {
        let prop = crate_.prop as usize;
        let (half, height) = self.shapes[prop][((crate_.fell + 1) / 2) as usize];
        self.halves[prop] = half;
        self.heights[prop] = height;
    }

    /// Whatever its kind.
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

    pub fn clear(&mut self) {
        for prop in 0..self.radii.len() {
            self.take(prop as i32);
        }
    }

    /// Props whose circle may come within `reach` of x, z (`SLACK` wider), in index order.
    pub fn near(&self, x: f64, z: f64, reach: f64, except_prop: i32) -> Vec<i32> {
        let mut found = Vec::new();
        self.near_into(&mut found, x, z, reach, except_prop);
        found
    }

    /// Into the asker's list, emptied first: asked at every step a bot probes, nothing made.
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
                    let half = self.halves[prop as usize];
                    if prop != except_prop
                        && SimMath::abs(at.x - x) <= half.x + within
                        && SimMath::abs(at.z - z) <= half.y + within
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

    pub fn covers(&self, prop: i32, x: f64, z: f64) -> bool {
        let at = self.feet[prop as usize];

        // Held as Godot's Vector2 holds it: a point a hair past the edge in doubles is on it.
        let off = Vec2::new(x - at.x, z - at.z).held();
        let half = self.halves[prop as usize];
        if half == Vec2::ZERO {
            return off.length() <= self.radii[prop as usize];
        }

        (off - off.clamp(-half, half)).length() <= self.radii[prop as usize]
    }

    /// What holds a circle at `point` off the prop, pushing it away; a circle's as ever it was.
    pub fn contact(&self, prop: i32, point: Vec2, radius: f64) -> Option<Contact> {
        let at = self.feet[prop as usize];
        self.contact_of(prop, Vec2::new(at.x, at.z), point, Vec2::ZERO, radius)
    }

    /// As `contact`, the prop's middle at `centre` and the other a box of inner half `other`.
    pub fn contact_of(
        &self,
        prop: i32,
        centre: Vec2,
        point: Vec2,
        other: Vec2,
        radius: f64,
    ) -> Option<Contact> {
        let half = self.halves[prop as usize] + other;
        if half == Vec2::ZERO {
            return PlaneShapes::circle_contact(centre, self.radii[prop as usize], point, radius);
        }

        let inner = Rect2::new(centre - half, half * 2.0);
        PlaneShapes::rect_contact(inner, point, self.radii[prop as usize] + radius)
    }

    pub fn top(&self, prop: i32) -> f64 {
        self.feet[prop as usize].y + self.heights[prop as usize]
    }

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

    /// Or the nearest edge cell's.
    fn cell_xz(&self, x: f64, z: f64) -> Vec2i {
        Vec2i::new(
            held((x - self.origin.x) / Self::CELL, self.columns - 1),
            held((z - self.origin.y) / Self::CELL, self.rows - 1),
        )
    }
}

/// Godot's clampi(floori()), clamped before the cast so one past 32 bits is still `most`.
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

fn remove_first(list: &mut Vec<i32>, value: i32) {
    if let Some(at) = list.iter().position(|&item| item == value) {
        list.remove(at);
    }
}
