//! The face of a deck's water, and where it has left her wet, read off `FloodField` (ADR 0159).

use crate::flood_field::FloodField;
use crate::flood_plan::{Deck, GRID};
use crate::flood_pool::{Pool, DX, SEEN};
use crate::mesh_builder::DrawVertex;
use glam::{Vec2, Vec3};

/// Metres the face of the water runs under a floor it has not reached, so its edge is cut by it.
const UNDER_LEAST: f32 = 0.003;
const UNDER_MOST: f32 = 0.03;
/// Metres it stays under a ceiling.
const CLEAR: f32 = 0.01;
/// The steepest a face is lit at.
const SLOPE_MOST: f32 = 0.8;

/// Vertices' tangents are the flow (way, m/s), their uv foam and choppiness, each 0 to 1.
#[derive(Clone, Debug, Default)]
pub struct FloodMesh {
    pub vertices: Vec<DrawVertex>,
    pub indices: Vec<u32>,
}

/// Reused between frames.
#[derive(Default)]
pub struct FloodMesher {
    face: Vec<f32>,
    flow: Vec<[f32; 2]>,
    corners: Vec<u32>,
}

impl FloodMesher {
    /// Every awake deck's water whose cell `takes` holds, added to `out`.
    pub fn add(&mut self, field: &FloodField, takes: impl Fn(usize) -> bool, out: &mut FloodMesh) {
        let up = Vec3::new(field.up.x as f32, field.up.y as f32, field.up.z as f32);
        for (_, deck, pool) in field.awake() {
            if takes(deck.cell) {
                self.deck(deck, pool, up, out);
            }
        }
    }

    fn deck(&mut self, deck: &Deck, pool: &Pool, up: Vec3, out: &mut FloodMesh) {
        let (from, to) = pool.window;
        let (nx, nz) = (deck.along, deck.wide);
        self.faces(deck, pool);
        self.flow.clear();
        self.flow.resize(nx * nz, [0.0; 2]);
        for j in 0..nz {
            for i in from..to {
                if pool.h[j * nx + i] >= SEEN {
                    self.flow[j * nx + i] = pool.flow(deck, i, j);
                }
            }
        }
        self.corners.clear();
        self.corners.resize((nx + 1) * (nz + 1), u32::MAX);

        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                if self.face[c].is_nan() {
                    continue;
                }
                let column = &deck.columns[c];
                let middle =
                    (self.face[c] - up.x * deck.x(i) as f32 - up.z * deck.z(j) as f32) / up.y;
                if middle > column.roof + 0.1 {
                    continue;
                }
                let mut quad = [0u32; 4];
                for (slot, (di, dj)) in quad.iter_mut().zip([(0, 0), (1, 0), (1, 1), (0, 1)]) {
                    *slot = self.corner(deck, pool, up, (i, j), (di, dj), out);
                }
                // Wound to face up: x along her, z to starboard.
                let [a, b, c, d] = quad;
                out.indices.extend_from_slice(&[a, d, c, a, c, b]);
            }
        }
    }

    /// Each column's face, run on under the floors it stops at; NaN where there is none.
    fn faces(&mut self, deck: &Deck, pool: &Pool) {
        let (from, to) = pool.window;
        let (nx, nz) = (deck.along, deck.wide);
        self.face.clear();
        self.face.resize(nx * nz, f32::NAN);
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                if pool.h[c] >= SEEN {
                    self.face[c] = pool.face(c);
                    continue;
                }
                if pool.bed[c].is_infinite() {
                    continue;
                }
                let mut best = f32::NEG_INFINITY;
                let mut deep = 0.0f32;
                let mut see = |at: usize, sill: f32| {
                    if pool.h[at] >= SEEN && pool.face(at) > sill {
                        best = best.max(pool.face(at));
                        deep = deep.max(pool.h[at]);
                    }
                };
                if i > from {
                    see(c - 1, pool.east[c - 1]);
                }
                if i + 1 < to {
                    see(c + 1, pool.east[c]);
                }
                if j > 0 {
                    see(c - nx, pool.south[c - nx]);
                }
                if j + 1 < nz {
                    see(c + nx, pool.south[c]);
                }
                if best > f32::NEG_INFINITY {
                    let under = (deep * 0.5 + UNDER_LEAST).min(UNDER_MOST);
                    self.face[c] = best.min(pool.bed[c] - under * pool.uy);
                }
            }
        }
    }

    /// Whether the water of two columns is one, over the sill between them.
    fn one(&self, a: usize, b: usize, sill: f32) -> bool {
        sill == f32::NEG_INFINITY || (self.face[a].max(self.face[b]) > sill)
    }

    /// A column's corner: the mean of the columns round it whose water is one with its own.
    fn corner(
        &mut self,
        deck: &Deck,
        pool: &Pool,
        up: Vec3,
        (i, j): (usize, usize),
        (di, dj): (usize, usize),
        out: &mut FloodMesh,
    ) -> u32 {
        let (from, to) = pool.window;
        let (nx, nz) = (deck.along, deck.wide);
        let c = j * nx + i;
        let key = (j + dj) * (nx + 1) + i + di;
        let aside = if di == 1 {
            (i + 1 < to).then(|| (c + 1, pool.east[c]))
        } else {
            (i > from).then(|| (c - 1, pool.east[c.max(1) - 1]))
        };
        let below = if dj == 1 {
            (j + 1 < nz).then(|| (c + nx, pool.south[c]))
        } else {
            (j > 0).then(|| (c - nx, pool.south[c.max(nx) - nx]))
        };
        let drawn = |at: usize| !self.face[at].is_nan();
        let aside = aside.filter(|&(at, sill)| drawn(at) && self.one(c, at, sill));
        let below = below.filter(|&(at, sill)| drawn(at) && self.one(c, at, sill));
        let across = {
            let at = |of: usize| {
                if dj == 1 {
                    of + nx
                } else {
                    of - nx
                }
            };
            let by_side = aside.filter(|_| if dj == 1 { j + 1 < nz } else { j > 0 });
            let by_side = by_side.and_then(|(side, _)| {
                let far = at(side);
                (drawn(far) && self.one(side, far, pool.south[side.min(far)])).then_some(far)
            });
            let by_below = below.filter(|_| if di == 1 { i + 1 < to } else { i > from });
            by_side.or_else(|| {
                by_below.and_then(|(under, _)| {
                    let far = if di == 1 { under + 1 } else { under - 1 };
                    (drawn(far) && self.one(under, far, pool.east[under.min(far)])).then_some(far)
                })
            })
        };

        let whole = aside.is_some() && below.is_some() && across.is_some();
        if whole && self.corners[key] != u32::MAX {
            return self.corners[key];
        }

        let edges = &deck.columns[c].edges;
        let line_x = (GRID * (deck.low[0] as f64 + (i + di) as f64)) as f32;
        let line_z = (GRID * (deck.low[1] as f64 + (j + dj) as f64)) as f32;
        let x = if aside.is_some() { line_x } else { edges[di] };
        let mut z = if below.is_some() {
            line_z
        } else {
            edges[2 + dj]
        };

        let mut sum = 0.0;
        let (mut foam, mut stir, mut flow) = (0.0, 0.0, Vec2::ZERO);
        let mut count = 0.0;
        for at in [Some(c), aside.map(|a| a.0), below.map(|b| b.0), across]
            .into_iter()
            .flatten()
        {
            sum += self.face[at];
            foam += pool.foam[at];
            stir += pool.stir[at];
            flow += Vec2::from(self.flow[at]);
            count += 1.0;
        }
        let face = sum / count;
        // Out to a wall the face runs on as it lies, not up the mean's slope.
        let height = |x: f32, z: f32| (face - up.x * x - up.z * z) / up.y;
        let roof = deck.columns[c].roof - CLEAR;
        z = deck.inside(i + di, height(x, z).min(roof), z);
        let y = height(x, z).min(roof);

        let slope = |a: Option<usize>, b: Option<usize>, sign: f32| match (a, b) {
            (Some(a), Some(b)) => (self.face[b] - self.face[a]) * sign / DX,
            _ => 0.0,
        };
        let (sx, sz) = (
            if di == 1 { 1.0 } else { -1.0 },
            if dj == 1 { 1.0 } else { -1.0 },
        );
        let (side, low) = (aside.map(|a| a.0), below.map(|b| b.0));
        let mean = |one: f32, two: f32, both: bool| if both { (one + two) * 0.5 } else { one };
        let along = mean(
            slope(Some(c), side, sx),
            slope(low, across, sx),
            low.is_some() && across.is_some(),
        );
        let over = mean(
            slope(Some(c), low, sz),
            slope(side, across, sz),
            side.is_some() && across.is_some(),
        );
        let (along, over) = (
            along.clamp(-SLOPE_MOST, SLOPE_MOST),
            over.clamp(-SLOPE_MOST, SLOPE_MOST),
        );
        let normal = Vec3::new(-(along - up.x) / up.y, 1.0, -(over - up.z) / up.y).normalize();

        let flow = flow / count;
        let speed = flow.length();
        let way = if speed > 1e-3 { flow / speed } else { Vec2::X };
        let made = out.vertices.len() as u32;
        out.vertices.push(DrawVertex {
            pos: [x, y, z],
            normal: normal.into(),
            tangent: [way.x, 0.0, way.y, if speed > 1e-3 { speed } else { 0.0 }],
            uv: [foam / count, stir / count],
            uv1: [0, 0],
        });
        if whole {
            self.corners[key] = made;
        }
        made
    }
}

/// Columns a deck's wet picture holds, along her and across.
pub const WET_WIDE: usize = 224;
pub const WET_HIGH: usize = 128;
/// Metres: a mark's height is kept from this far under its deck's floor, over this range.
pub const MARK_UNDER: f32 = 1.0;
pub const MARK_RANGE: f32 = 5.0;

/// A deck's picture: its first column on her lattice, its floor and its top.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WetDeck {
    pub low: [i32; 2],
    pub floor: f32,
    pub top: f32,
}

/// How her floors and walls near the eye stand wet: two bytes a column, the mark and the damp.
#[derive(Clone, Debug, Default)]
pub struct WetDecks {
    pub decks: Vec<WetDeck>,
    pub columns: Vec<u8>,
}

/// A column's mark and damp; one in a wall or a piece of furniture has its wettest neighbour's.
fn wet_at(deck: &Deck, pool: &Pool, i: usize, j: usize) -> (f32, f32) {
    let at = deck.at(i, j);
    let own = |at: usize| {
        let bed = deck.columns[at].bed;
        let floor = if bed.is_finite() {
            bed
        } else {
            deck.floor as f32
        };
        (pool.mark[at].max(floor + 0.1), pool.damp[at])
    };
    if pool.bed[at].is_finite() {
        return own(at);
    }
    let (nx, nz) = (deck.along, deck.wide);
    let round = [
        (i > 0).then(|| at - 1),
        (i + 1 < nx).then_some(at + 1),
        (j > 0).then(|| at - nx),
        (j + 1 < nz).then_some(at + nx),
    ];
    let near = round
        .into_iter()
        .flatten()
        .filter(|&beside| pool.bed[beside].is_finite());
    near.map(own)
        .fold(own(at), |most, wet| (most.0.max(wet.0), most.1.max(wet.1)))
}

impl WetDecks {
    pub fn read(field: &FloodField) -> WetDecks {
        let mut wet = WetDecks::default();
        for (_, deck, pool) in field.awake() {
            let (from, to) = pool.window;
            let first = wet.columns.len();
            wet.columns.resize(first + WET_WIDE * WET_HIGH * 2, 0);
            for j in 0..deck.wide.min(WET_HIGH) {
                for i in from..to.min(from + WET_WIDE) {
                    let (mark, damp) = wet_at(deck, pool, i, j);
                    let mark = (mark - deck.floor as f32 + MARK_UNDER) / MARK_RANGE;
                    let into = first + (j * WET_WIDE + i - from) * 2;
                    wet.columns[into] = (mark.clamp(0.0, 1.0) * 255.0) as u8;
                    wet.columns[into + 1] = (damp * 255.0) as u8;
                }
            }
            wet.decks.push(WetDeck {
                low: [deck.low[0] + from as i32, deck.low[1]],
                floor: deck.floor as f32,
                top: deck.top as f32,
            });
        }
        wet
    }
}
