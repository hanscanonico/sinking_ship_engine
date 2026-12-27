//! Her floors as columns of `GRID` metres her water runs over: beds, sills, holes (ADR 0159).

use crate::hull_shape::HullShape;
use crate::stair_steps::StairSteps;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;

/// Metres.
pub const GRID: f64 = 0.25;
/// A cell's floors further apart than this are decks of their own.
const DECKS_APART: f64 = 1.2;
/// What stands this high off its floor turns water; what hangs higher than `UNDER` lets it by.
const WALL_LEAST: f64 = 0.6;
const UNDER: f64 = 0.3;
/// A floor this far over another is its ceiling, not a step.
const HEADROOM: f64 = 1.2;
/// Metres a stair's strings stand over its steps.
const STRING_HIGH: f32 = 0.22;
/// A stair's end this far over the floor there is its back, not its foot.
const STEP_OFF: f32 = 0.5;
/// Metres a sheet runs into the wall it meets.
pub const TUCK: f32 = 0.02;
/// Heights her shell's breadth is kept at, from a deck's floor to its ceiling.
pub(crate) const RIBS: usize = 6;

/// One column: where its floor is, and where its water's face ends on each side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    /// Ship y; NaN where no water stands (a pillar, outside her).
    pub bed: f32,
    pub roof: f32,
    /// No floor of this deck: open over what lies under it.
    pub hole: bool,
    /// Low x, high x, low z, high z, against the walls there; used while they part the water.
    pub edges: [f32; 4],
}

/// One floor of a flood cell; columns row by row, x first.
#[derive(Clone, Debug)]
pub struct Deck {
    pub cell: usize,
    /// On her lattice: column i stands at `GRID` * (low + i + 0.5).
    pub low: [i32; 2],
    pub along: usize,
    pub wide: usize,
    /// Ship y most of it lies at, and where the next deck (or the cell's top) begins.
    pub floor: f64,
    pub top: f64,
    pub columns: Vec<Column>,
    /// Columns whose floor is a stair's, in order, and the ship y of the floor under it.
    pub under_stairs: Vec<(usize, f32)>,
    pub stairs: Vec<StairSteps>,
    /// Ship y water must stand over to pass to the next column in x, in z; infinity: never.
    pub east: Vec<f32>,
    pub south: Vec<f32>,
    /// Faces only a stair's strings part, in order: column * 2 (+ 1 in z), and by how much.
    pub strung: Vec<(usize, f32)>,
    /// Port then starboard half-breadths at each lattice line in x, `RIBS` up.
    pub(crate) ribs: Vec<[f32; 2]>,
}

impl Deck {
    pub fn x(&self, i: usize) -> f64 {
        GRID * (self.low[0] as f64 + i as f64 + 0.5)
    }

    pub fn z(&self, j: usize) -> f64 {
        GRID * (self.low[1] as f64 + j as f64 + 0.5)
    }

    pub fn at(&self, i: usize, j: usize) -> usize {
        j * self.along + i
    }

    pub fn column_of(&self, x: f64, z: f64) -> Option<usize> {
        let i = (x / GRID).floor() as i32 - self.low[0];
        let j = (z / GRID).floor() as i32 - self.low[1];
        (i >= 0 && j >= 0 && (i as usize) < self.along && (j as usize) < self.wide)
            .then(|| self.at(i as usize, j as usize))
    }

    pub fn stair(&self, column: usize) -> bool {
        let found = self
            .under_stairs
            .binary_search_by_key(&column, |under| under.0);
        found.is_ok()
    }

    /// `z` held inside her shell at lattice line `line` and ship height `y`.
    pub fn inside(&self, line: usize, y: f32, z: f32) -> f32 {
        let t = ((y - self.floor as f32) / (self.top - self.floor).max(0.1) as f32).clamp(0.0, 1.0)
            * (RIBS - 1) as f32;
        let low = (t as usize).min(RIBS - 2);
        let share = t - low as f32;
        let (a, b) = (
            self.ribs[line * RIBS + low],
            self.ribs[line * RIBS + low + 1],
        );
        let port = a[0] + (b[0] - a[0]) * share;
        let starboard = a[1] + (b[1] - a[1]) * share;
        z.clamp(-port.max(0.0), starboard.max(0.0))
    }
}

/// Each cell's decks from the lowest up; `stepped` is `Grand::stairs_drawn` of the layout.
pub fn decks(
    layout: &ShipLayout,
    stepped: &[Option<StairSteps>],
    structure: &ShipStructure,
    shell: Option<&HullShape>,
    cell: usize,
) -> Vec<Deck> {
    let box_ = &structure.cells[cell];
    let (low, high) = (box_.low, box_.high);
    let meets = |area: &sim::rect2::Rect2| {
        let end = area.end();
        area.position.x < high.x && end.x > low.x && area.position.y < high.z && end.y > low.z
    };
    let mut heights: Vec<(f64, f64)> = layout
        .platforms
        .iter()
        .filter(|p| p.height >= low.y - 0.2 && p.height < high.y - 0.4 && meets(&p.area))
        .map(|p| (p.height, p.area.size.x * p.area.size.y))
        .collect();
    heights.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut floors: Vec<Vec<(f64, f64)>> = Vec::new();
    for height in heights {
        match floors.last_mut() {
            Some(deck) if height.0 - deck[deck.len() - 1].0 <= DECKS_APART => deck.push(height),
            _ => floors.push(vec![height]),
        }
    }
    if floors
        .first()
        .is_none_or(|deck| deck[0].0 > low.y + DECKS_APART)
    {
        floors.insert(0, vec![(low.y, 0.0)]);
    }

    let nominal: Vec<f64> = floors
        .iter()
        .map(|deck| {
            let mut best = (deck[0].0, f64::NEG_INFINITY);
            for &(height, _) in deck {
                let area: f64 = deck.iter().filter(|d| d.0 == height).map(|d| d.1).sum();
                if area > best.1 {
                    best = (height, area);
                }
            }
            best.0
        })
        .collect();
    (0..floors.len())
        .map(|at| {
            let band = (floors[at][0].0, floors[at][floors[at].len() - 1].0);
            let top = nominal.get(at + 1).copied().unwrap_or(high.y);
            deck_of(
                layout,
                stepped,
                structure,
                shell,
                cell,
                band,
                nominal[at],
                top,
                at == 0,
            )
        })
        .collect()
}

#[expect(clippy::too_many_arguments, reason = "one caller, each named there")]
fn deck_of(
    layout: &ShipLayout,
    stepped: &[Option<StairSteps>],
    structure: &ShipStructure,
    shell: Option<&HullShape>,
    cell: usize,
    band: (f64, f64),
    floor: f64,
    top: f64,
    lowest: bool,
) -> Deck {
    let box_ = &structure.cells[cell];
    let (low, high) = (box_.low, box_.high);
    let first = |from: f64| ((from / GRID) - 0.5 + 1e-6).ceil() as i32;
    let last = |to: f64| ((to / GRID) - 0.5 - 1e-6).floor() as i32;
    let start = [first(low.x), first(low.z)];
    let along = (last(high.x) - start[0] + 1).max(1) as usize;
    let wide = (last(high.z) - start[1] + 1).max(1) as usize;
    let mut deck = Deck {
        cell,
        low: start,
        along,
        wide,
        floor,
        top,
        columns: Vec::with_capacity(along * wide),
        under_stairs: Vec::new(),
        stairs: Vec::new(),
        east: vec![f32::NEG_INFINITY; along * wide],
        south: vec![f32::NEG_INFINITY; along * wide],
        strung: Vec::new(),
        ribs: Vec::with_capacity((along + 1) * RIBS),
    };
    set_ribs(&mut deck, structure, shell, (low.x, high.x));

    // Openings in this cell's own floor, where no platform is its floor's hole and not its bed.
    let below: Vec<&ShipOpening> = structure
        .openings
        .iter()
        .filter(|o| {
            o.facing() == 1
                && matches!(
                    o.kind,
                    OpeningKind::Stairwell | OpeningKind::Hatch | OpeningKind::Open
                )
                && (o.centre.y - low.y).abs() < 0.6
                && o.joins.contains(&box_.name)
        })
        .collect();
    let platforms: Vec<_> = layout
        .platforms
        .iter()
        .filter(|p| {
            let end = p.area.end();
            p.area.position.x < high.x
                && end.x > low.x
                && p.area.position.y < high.z
                && end.y > low.z
                && p.height >= band.0 - 0.01
        })
        .collect();
    for j in 0..wide {
        for i in 0..along {
            let (x, z) = (deck.x(i), deck.z(j));
            let mut bed = f64::NEG_INFINITY;
            let mut roof = top;
            for platform in &platforms {
                if !platform.contains(x, z) {
                    continue;
                }
                if platform.height <= band.1 + 0.01 {
                    bed = bed.max(platform.height);
                } else if platform.height > floor + HEADROOM {
                    roof = roof.min(platform.height - layout.deck_thickness);
                }
            }
            let mut hole = false;
            if bed == f64::NEG_INFINITY {
                let open = below.iter().any(|o| {
                    (x - o.centre.x).abs() <= o.size.x * 0.5
                        && (z - o.centre.z).abs() <= o.size.z * 0.5
                });
                hole = !lowest || open;
                bed = if hole {
                    floor
                } else {
                    low.y.max(band.0.min(floor))
                };
            }

            // Where her side leans out, the floor of a column is her shell.
            let line = i;
            let ribs = &deck.ribs[line * RIBS..(line + 1) * RIBS];
            let held = ribs.iter().position(|r| {
                if z < 0.0 {
                    -z <= r[0] as f64
                } else {
                    z <= r[1] as f64
                }
            });
            let bed = match held {
                None => f64::NAN,
                Some(0) => bed,
                Some(rib) => {
                    bed.max(floor + (top - floor) * (rib as f64 - 0.5) / (RIBS - 1) as f64)
                }
            };
            let (x0, z0) = ((x - GRID * 0.5).max(low.x), (z - GRID * 0.5).max(low.z));
            let (x1, z1) = ((x + GRID * 0.5).min(high.x), (z + GRID * 0.5).min(high.z));
            deck.columns.push(Column {
                bed: bed as f32,
                roof: roof as f32,
                hole,
                edges: [x0 as f32, x1 as f32, z0 as f32, z1 as f32],
            });
        }
    }
    stretch_to_box(&mut deck, low, high);

    let stairs = stand_stairs(&mut deck, layout, stepped, band);

    for blocker in &layout.blockers {
        wall(&mut deck, blocker);
    }
    for (ramp, steps) in &stairs {
        string(&mut deck, ramp, steps);
    }
    deck.strung.sort_by_key(|face| face.0);
    deck
}

/// How wide she is at each lattice line of the deck, from its floor up.
fn set_ribs(
    deck: &mut Deck,
    structure: &ShipStructure,
    shell: Option<&HullShape>,
    (low, high): (f64, f64),
) {
    let (floor, top) = (deck.floor, deck.top);
    for line in 0..=deck.along {
        let x = (GRID * (deck.low[0] as f64 + line as f64)).clamp(low + 0.01, high - 0.01);
        for rib in 0..RIBS {
            let y = floor + (top - floor) * rib as f64 / (RIBS - 1) as f64;
            let breadth = |way: i32| {
                let own = structure.half_breadth(x, y, way);
                let drawn = shell.map_or(f64::NAN, |shell| shell.breadth(x, y, way));
                let mut most = if own > 0.0 { own } else { f64::INFINITY };
                if !drawn.is_nan() {
                    most = most.min(drawn);
                }
                (most.min(1e3) - crate::inner_water::INSET).max(0.0) as f32
            };
            deck.ribs.push([breadth(-1), breadth(1)]);
        }
    }
}

/// Stairs that stand on this deck are its floor, up to the next: each, and its columns.
fn stand_stairs<'a>(
    deck: &mut Deck,
    layout: &'a ShipLayout,
    stepped: &[Option<StairSteps>],
    band: (f64, f64),
) -> Vec<(&'a ShipRamp, Vec<usize>)> {
    let mut stairs = Vec::new();
    for (ramp, stepped) in layout.ramps.iter().zip(stepped) {
        let base = ramp.base();
        if base < band.0 - 0.4 || base > band.1 + 0.4 {
            continue;
        }
        let mut steps = Vec::new();
        each_column(deck, &ramp.area, |deck, at, x, z| {
            let height = ramp.height_at(x, z).min(deck.top - 0.02) as f32;
            let column = &mut deck.columns[at];
            if !column.bed.is_nan() && height > column.bed {
                if !column.hole && stepped.is_some() {
                    deck.under_stairs.push((at, column.bed));
                }
                column.bed = height;
                column.hole = false;
                steps.push(at);
            }
        });
        if let Some(stepped) = stepped.filter(|_| !steps.is_empty()) {
            deck.stairs.push(stepped);
            stairs.push((ramp, steps));
        }
    }
    deck.under_stairs.sort_by_key(|under| under.0);
    deck.under_stairs.dedup_by_key(|under| under.0);
    stairs
}

/// A stair's strings, and the back of its top step, hold what runs down it: it leaves at its foot.
fn string(deck: &mut Deck, ramp: &ShipRamp, steps: &[usize]) {
    let nx = deck.along;
    let last = deck.columns.len() - nx;
    let (along, across) = if ramp.axis == RampAxis::X {
        (1, nx)
    } else {
        (nx, 1)
    };
    let on = |at: usize| steps.binary_search(&at).is_ok();
    for &at in steps {
        let bed = deck.columns[at].bed;
        let held = bed + STRING_HIGH;
        let beside = |by: usize, ahead: bool| match (by == 1, ahead) {
            (true, true) => (at % nx + 1 < nx).then(|| at + 1),
            (true, false) => (at % nx > 0).then(|| at - 1),
            (false, true) => (at < last).then(|| at + nx),
            (false, false) => (at >= nx).then(|| at - nx),
        };
        for (by, ahead) in [
            (along, true),
            (along, false),
            (across, true),
            (across, false),
        ] {
            let Some(next) = beside(by, ahead).filter(|&next| !on(next)) else {
                continue;
            };
            let falls = bed - deck.columns[next].bed;
            if by == along && falls < STEP_OFF {
                continue;
            }
            let sills = if by == 1 {
                &mut deck.east
            } else {
                &mut deck.south
            };
            let sill = &mut sills[at.min(next)];
            if held > *sill {
                let face = at.min(next) * 2 + usize::from(by != 1);
                deck.strung.push((face, held - *sill));
                *sill = held;
            }
        }
    }
}

/// A cell's box seldom ends on the lattice: its last columns reach it.
fn stretch_to_box(deck: &mut Deck, low: Vec3, high: Vec3) {
    for j in 0..deck.wide {
        let (a, b) = (deck.at(0, j), deck.at(deck.along - 1, j));
        deck.columns[a].edges[0] = low.x as f32;
        deck.columns[b].edges[1] = high.x as f32;
    }
    for i in 0..deck.along {
        let (a, b) = (deck.at(i, 0), deck.at(i, deck.wide - 1));
        deck.columns[a].edges[2] = low.z as f32;
        deck.columns[b].edges[3] = high.z as f32;
    }
}

fn each_column(
    deck: &mut Deck,
    area: &sim::rect2::Rect2,
    mut each: impl FnMut(&mut Deck, usize, f64, f64),
) {
    let end = area.end();
    let place = |at: f64, low: i32| (at / GRID - 0.5).ceil() as i32 - low;
    let (i0, j0) = (
        place(area.position.x, deck.low[0]).max(0),
        place(area.position.y, deck.low[1]).max(0),
    );
    let mut j = j0 as usize;
    while j < deck.wide && deck.z(j) <= end.y {
        let mut i = i0 as usize;
        while i < deck.along && deck.x(i) <= end.x {
            let (x, z, at) = (deck.x(i), deck.z(j), deck.at(i, j));
            each(deck, at, x, z);
            i += 1;
        }
        j += 1;
    }
}

/// A column's edge at a wall's `face`; past its own `line` where the wall `fills` the next one.
fn up_to(edge: f32, line: f32, face: f32, fills: bool) -> f32 {
    if fills && edge == line {
        face
    } else {
        edge.min(face)
    }
}

/// Faces between columns a blocker stands across are sills as high as it.
fn wall(deck: &mut Deck, blocker: &ShipBlocker) {
    if blocker.bottom >= deck.top || blocker.top <= deck.floor - DECKS_APART {
        return;
    }
    let (from, to) = match blocker.shape {
        BlockerShape::Box => (blocker.area.position, blocker.area.end()),
        BlockerShape::Cylinder => {
            let reach = sim::vec2::Vec2::new(blocker.radius * 0.85, blocker.radius * 0.85);
            (blocker.centre - reach, blocker.centre + reach)
        }
    };
    let stands = |column: &Column| {
        let bed = column.bed as f64;
        blocker.bottom <= bed + UNDER && blocker.top >= bed + WALL_LEAST
    };
    let height = if blocker.top >= deck.top - 0.5 {
        f32::INFINITY
    } else {
        blocker.top as f32
    };
    let whole = height.is_infinite();
    // The column before it, also where its face is on the next one's middle.
    let low = |at: f64, from: i32| ((at / GRID - 0.5).ceil() as i32 - 1 - from).max(0) as usize;
    let (i0, j0) = (low(from.x, deck.low[0]), low(from.y, deck.low[1]));
    for j in j0..deck.wide {
        let z = deck.z(j);
        if z - GRID > to.y {
            break;
        }
        for i in i0..deck.along {
            let x = deck.x(i);
            if x - GRID > to.x {
                break;
            }
            let at = deck.at(i, j);
            if !stands(&deck.columns[at]) {
                continue;
            }
            let inside_x = x >= from.x && x <= to.x;
            let inside_z = z >= from.y && z <= to.y;
            if inside_x && inside_z {
                let column = &mut deck.columns[at];
                if height.is_infinite() {
                    column.bed = f32::NAN;
                } else {
                    column.bed = column.bed.max(height);
                }
            }
            if inside_z && i + 1 < deck.along && x <= to.x && x + GRID >= from.x {
                deck.east[at] = deck.east[at].max(height);
                let line = (x + GRID * 0.5) as f32;
                let fills = [inside_x, x + GRID >= from.x && x + GRID <= to.x].map(|f| f && whole);
                let edge = &mut deck.columns[at].edges[1];
                *edge = up_to(*edge, line, from.x as f32 + TUCK, fills[1]).max(x as f32);
                let next = &mut deck.columns[at + 1].edges[0];
                *next = -up_to(-*next, -line, TUCK - to.x as f32, fills[0]);
                *next = next.min((x + GRID) as f32);
            }
            if inside_x && j + 1 < deck.wide && z <= to.y && z + GRID >= from.y {
                deck.south[at] = deck.south[at].max(height);
                let under = deck.at(i, j + 1);
                let line = (z + GRID * 0.5) as f32;
                let fills = [inside_z, z + GRID >= from.y && z + GRID <= to.y].map(|f| f && whole);
                let edge = &mut deck.columns[at].edges[3];
                *edge = up_to(*edge, line, from.y as f32 + TUCK, fills[1]).max(z as f32);
                let next = &mut deck.columns[under].edges[2];
                *next = -up_to(-*next, -line, TUCK - to.y as f32, fills[0]);
                *next = next.min((z + GRID) as f32);
            }
        }
    }
}

/// Where water passes between two decks side by side: a column of each, and the way it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    /// Index into the structure's openings.
    pub opening: usize,
    pub from: (usize, usize),
    pub to: (usize, usize),
    /// 0 along her, 2 across.
    pub axis: usize,
    /// Ship y of its foot and its head.
    pub sill: f32,
    pub head: f32,
}

/// Openings flat across x or z, joined column by column; `decks_of` gives each cell's decks.
pub fn links(structure: &ShipStructure, decks: &[Deck]) -> Vec<Link> {
    let cell_named = |name: &str| structure.cells.iter().position(|cell| cell.name == name);
    let deck_at = |cell: usize, x: f64, y: f64, z: f64| {
        decks
            .iter()
            .enumerate()
            .filter(|(_, deck)| deck.cell == cell && deck.floor <= y)
            .filter_map(|(index, deck)| Some((index, deck.column_of(x, z)?)))
            .next_back()
    };
    let mut found = Vec::new();
    for (index, opening) in structure.openings.iter().enumerate() {
        let axis = opening.facing();
        if (axis != 0 && axis != 2) || opening.joins.len() != 2 {
            continue;
        }
        let axis = axis as usize;
        if matches!(
            opening.kind,
            OpeningKind::Leak | OpeningKind::Vent | OpeningKind::FloorGaps
        ) {
            continue;
        }
        let (Some(first), Some(second)) =
            (cell_named(&opening.joins[0]), cell_named(&opening.joins[1]))
        else {
            continue;
        };
        let across = 2 - axis;
        let width = opening.size[across];
        let rows = ((width / GRID).round() as usize).max(1);
        let (sill, head) = (
            opening.centre.y - opening.size.y * 0.5,
            opening.centre.y + opening.size.y * 0.5,
        );
        let middle = opening.centre.y;
        let side = |cell: usize| {
            let box_ = &structure.cells[cell];
            let here = (box_.low[axis] + box_.high[axis]) * 0.5;
            if here < opening.centre[axis] {
                -GRID * 0.5
            } else {
                GRID * 0.5
            }
        };
        for row in 0..rows {
            let along =
                opening.centre[across] - width * 0.5 + width * (row as f64 + 0.5) / rows as f64;
            let place = |cell: usize| {
                let off = opening.centre[axis] + side(cell);
                if axis == 0 {
                    (off, along)
                } else {
                    (along, off)
                }
            };
            let (a, b) = (place(first), place(second));
            if let (Some(from), Some(to)) = (
                deck_at(first, a.0, middle, a.1),
                deck_at(second, b.0, middle, b.1),
            ) {
                // From the side low along the axis to the side high.
                let (from, to) = if side(first) < side(second) {
                    (from, to)
                } else {
                    (to, from)
                };
                found.push(Link {
                    opening: index,
                    from,
                    to,
                    axis,
                    sill: sill as f32,
                    head: head as f32,
                });
            }
        }
    }
    found
}

/// Dry over its floor by less than this, as the sim reads it.
pub const DRY: f64 = CellMap::DRY;

#[cfg(test)]
mod tests {
    use super::*;
    use sim::rect2::Rect2;

    fn floor(side: usize) -> Deck {
        let count = side * side;
        let mut deck = Deck {
            cell: 0,
            low: [0, 0],
            along: side,
            wide: side,
            floor: 0.0,
            top: 3.0,
            under_stairs: Vec::new(),
            stairs: Vec::new(),
            strung: Vec::new(),
            columns: Vec::new(),
            east: vec![f32::NEG_INFINITY; count],
            south: vec![f32::NEG_INFINITY; count],
            ribs: Vec::new(),
        };
        for at in 0..count {
            let (x, z) = (deck.x(at % side), deck.z(at / side));
            let half = GRID * 0.5;
            deck.columns.push(Column {
                bed: 0.0,
                roof: 3.0,
                hole: false,
                edges: [x - half, x + half, z - half, z + half].map(|edge| edge as f32),
            });
        }
        deck
    }

    fn standing(area: Rect2) -> ShipBlocker {
        ShipBlocker {
            area,
            bottom: 0.0,
            top: 3.0,
            ..Default::default()
        }
    }

    #[test]
    fn water_reaches_a_wall_thinner_than_the_columns_it_stands_in() {
        let mut deck = floor(8);
        wall(&mut deck, &standing(Rect2::from_xywh(0.0, 0.84, 2.0, 0.06)));
        wall(&mut deck, &standing(Rect2::from_xywh(1.35, 0.9, 0.06, 1.1)));
        let edges = |i: usize, j: usize| deck.columns[deck.at(i, j)].edges;
        assert!(deck.columns[deck.at(2, 3)].bed.is_nan(), "the wall's own");
        let reaches = |edge: f32, face: f32| assert!((edge - face).abs() < 1e-5, "{edge}, {face}");
        reaches(edges(2, 2)[3], 0.84 + TUCK);
        reaches(edges(2, 4)[2], 0.90 - TUCK);
        reaches(edges(4, 6)[1], 1.35 + TUCK);
        reaches(edges(6, 6)[0], 1.41 - TUCK);
        reaches(edges(2, 6)[1], 0.75);
    }

    #[test]
    fn water_reaches_a_wall_whose_face_is_on_a_columns_middle() {
        let mut deck = floor(8);
        wall(
            &mut deck,
            &standing(Rect2::from_xywh(0.875, 0.875, 0.5, 0.5)),
        );
        let edges = |i: usize, j: usize| deck.columns[deck.at(i, j)].edges;
        for (edge, face) in [
            (edges(4, 2)[3], 0.875 + TUCK),
            (edges(4, 6)[2], 1.375 - TUCK),
            (edges(2, 4)[1], 0.875 + TUCK),
            (edges(6, 4)[0], 1.375 - TUCK),
        ] {
            assert!((edge - face).abs() < 1e-5, "{edge}, {face}");
        }
    }
}
