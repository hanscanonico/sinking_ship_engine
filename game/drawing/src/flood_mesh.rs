//! The face of a deck's water, and where it has left her wet, read off `FloodField` (ADR 0159).

use crate::flood_calm::{self, Calm};
use crate::flood_field::FloodField;
use crate::flood_plan::{Deck, Link, GRID};
use crate::flood_pool::{Pool, DX, SEEN};
use crate::flood_spray;
use crate::flood_stairs;
use crate::maths::smoothstep;
use crate::mesh_builder::DrawVertex;
use glam::{Vec2, Vec3};

/// Metres the face of the water runs under a floor it has not reached, so its edge is cut by it.
const UNDER_LEAST: f32 = 0.003;
const UNDER_MOST: f32 = 0.03;
/// Metres it stays under a ceiling.
const CLEAR: f32 = 0.01;
/// The steepest a face is lit at.
const SLOPE_MOST: f32 = 0.8;
/// Times a face is evened with those beside it, and the share of its depth it may move by.
const RAMP_PASSES: usize = 3;
const RAMP_SHARE: f32 = 0.65;
/// Columns before a front that are pushed on with it: fewer, it folds over its own foot.
const PUSHED: isize = 3;

/// Cuts a side of a column near the eye; metres to where they are whole, and where they end.
const FINE: usize = 4;
const FINE_WHOLE: f32 = 3.5;
const FINE_TO: f32 = 5.5;
/// Metres a rounded face may stand over both its corners.
const CREST: f32 = 0.03;
/// Metres under a ceiling where waves lie down, and off the eye where they do and stand whole.
const UNDER_ROOF: f32 = 0.15;
const EYE_CLEAR: (f32, f32) = (0.25, 1.4);

/// Metres of water that uv1.y tells apart; `RIPPLE_DEEP` in `clear.wgsl`.
const DEEP: f32 = 0.5;

/// Tangents are the flow (way, m/s), uv foam and choppiness (1 to 2: a front), uv1 waves, depth.
#[derive(Clone, Debug, Default)]
pub struct FloodMesh {
    pub vertices: Vec<DrawVertex>,
    pub indices: Vec<u32>,
    /// What falls from step to step, as a pour's corners are.
    pub falls: (Vec<DrawVertex>, Vec<u32>),
}

/// Reused between frames.
#[derive(Default)]
pub struct FloodMesher {
    face: Vec<f32>,
    /// Per column under a stair, the water met before it and after it, and how many columns off.
    met: Vec<[(usize, f32); 2]>,
    flow: Vec<[f32; 2]>,
    /// Foam and stir.
    broken: Vec<[f32; 2]>,
    corners: Vec<u32>,
    /// Faces as they stood, and as the last pass left them.
    stood: Vec<f32>,
    before: Vec<f32>,
    /// Every awake deck's, read before any is laid: two rooms' water meets at one height.
    read: Vec<Read>,
    /// By deck, column and side (low x, high x, low z, high z): what stands past an open passage.
    beyond: Vec<([usize; 3], Beyond)>,
    laying: usize,
    /// The way a front is pushed on over each column, 0 to 1 long.
    pushed: Vec<Vec2>,
}

#[derive(Default)]
struct Read {
    deck: usize,
    runs: bool,
    face: Vec<f32>,
    flow: Vec<[f32; 2]>,
    broken: Vec<[f32; 2]>,
}

#[derive(Clone, Copy)]
struct Beyond {
    face: f32,
    deep: f32,
    broken: Vec2,
    flow: Vec2,
}

impl FloodMesher {
    /// Where every awake deck's water stands; before the `add`s of a frame.
    pub fn read(&mut self, field: &FloodField, eye: sim::vec3::Vec3) {
        let up = Vec3::new(field.up.x as f32, field.up.y as f32, field.up.z as f32);
        let near: Vec<_> = field.awake().collect();
        self.read.resize_with(near.len(), Read::default);
        for (at, &(index, deck, pool)) in near.iter().enumerate() {
            self.stand(deck, pool, up, eye);
            self.read[at].deck = index;
            self.read[at].runs = self.under_stairs(deck, pool);
            self.swap(at);
        }
        self.meet(&near, field.passing());
    }

    fn swap(&mut self, at: usize) {
        let read = &mut self.read[at];
        std::mem::swap(&mut self.face, &mut read.face);
        std::mem::swap(&mut self.flow, &mut read.flow);
        std::mem::swap(&mut self.broken, &mut read.broken);
    }

    fn meet<'a>(
        &mut self,
        near: &[(usize, &Deck, &Pool)],
        passing: impl Iterator<Item = &'a Link>,
    ) {
        self.beyond.clear();
        let place = |deck: usize| near.iter().position(|near| near.0 == deck);
        for link in passing {
            let ((a, from), (b, to)) = (link.from, link.to);
            let (Some(one), Some(other)) = (place(a), place(b)) else {
                continue;
            };
            let stands = |at: usize, column: usize| {
                let (_, deck, pool) = near[at];
                let read = &self.read[at];
                (pool.within(deck, column) && !read.face[column].is_nan()).then(|| Beyond {
                    face: read.face[column],
                    deep: pool.h[column],
                    broken: read.broken[column].into(),
                    flow: read.flow[column].into(),
                })
            };
            let (Some(here), Some(there)) = (stands(one, from), stands(other, to)) else {
                continue;
            };
            let (_, deck, pool) = near[one];
            let sill = pool.bed[from] + pool.uy * (link.sill - deck.columns[from].bed);
            if here.face.max(there.face) > sill {
                self.beyond.push(([a, from, link.axis + 1], there));
                self.beyond.push(([b, to, link.axis], here));
            }
        }
        self.beyond.sort_by_key(|beyond| beyond.0);
        self.beyond.dedup_by_key(|beyond| beyond.0);
    }

    fn past(&self, column: usize, side: usize) -> Option<Beyond> {
        let key = [self.laying, column, side];
        let at = self.beyond.binary_search_by_key(&key, |beyond| beyond.0);
        at.ok().map(|at| self.beyond[at].1)
    }

    /// Every awake deck's water whose cell `takes` holds, added to `out`.
    pub fn add(
        &mut self,
        field: &FloodField,
        eye: sim::vec3::Vec3,
        takes: impl Fn(usize) -> bool,
        out: &mut FloodMesh,
    ) {
        let up = Vec3::new(field.up.x as f32, field.up.y as f32, field.up.z as f32);
        let mut decks: Vec<_> = field
            .awake()
            .enumerate()
            .filter(|(_, (_, deck, _))| takes(deck.cell))
            .map(|(at, (_, deck, pool))| (away(deck, eye), at, deck, pool))
            .collect();
        decks.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, at, deck, pool) in decks {
            self.swap(at);
            self.laying = self.read[at].deck;
            self.deck(deck, pool, (up, eye), self.read[at].runs, out);
            self.swap(at);
        }
    }

    fn deck(
        &mut self,
        deck: &Deck,
        pool: &Pool,
        (up, eye): (Vec3, sim::vec3::Vec3),
        runs: bool,
        out: &mut FloodMesh,
    ) {
        let first = out.vertices.len();
        self.lay(deck, pool, up, eye, out);
        self.run_on(deck, pool, up, &mut out.vertices[first..]);
        if runs {
            let seen = Vec3::new(eye.x as f32, eye.y as f32, eye.z as f32);
            let stands = |x: f32, z: f32| {
                let at = deck.column_of(x as f64, z as f64)?;
                let face = self.face[at];
                (!face.is_nan()).then(|| (face - up.x * x - up.z * z) / up.y)
            };
            flood_stairs::lay(deck, pool, seen, stands, out);
        }
    }

    fn stand(&mut self, deck: &Deck, pool: &Pool, up: Vec3, eye: sim::vec3::Vec3) {
        let (from, to) = pool.window;
        let (nx, nz) = (deck.along, deck.wide);
        let seen = Vec3::new(eye.x as f32, eye.y as f32, eye.z as f32);
        let calm = Calm::round(deck, pool, up, seen);
        self.faces(deck, pool, calm.as_ref());
        self.flow.clear();
        self.flow.resize(nx * nz, [0.0; 2]);
        for j in 0..nz {
            for i in from..to {
                if pool.h[j * nx + i] >= SEEN {
                    self.flow[j * nx + i] = pool.flow(deck, i, j);
                }
            }
        }
        self.broken.clear();
        let broken = pool.foam.iter().zip(&pool.stir);
        self.broken
            .extend(broken.map(|(&foam, &stir)| [foam, stir.min(1.0)]));
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                if pool.h[c] >= SEEN {
                    if let Some(tumbles) = flood_spray::front(deck, pool, i, j) {
                        let (di, dj) = flood_spray::way(self.flow[c]).1;
                        let leads = c.wrapping_add_signed(dj * nx as isize + di);
                        // The thin slow column that leads it is as much its front, or it ends bare.
                        for at in [c, leads] {
                            if pool.h[at] >= SEEN {
                                self.broken[at][1] = self.broken[at][1].max(1.0 + tumbles);
                            }
                        }
                    }
                }
            }
        }
    }

    /// A flood's front runs on in tongues: pushed by place alone, its mesh neither parts nor folds.
    fn run_on(&mut self, deck: &Deck, pool: &Pool, up: Vec3, laid: &mut [DrawVertex]) {
        let (from, to) = pool.window;
        let (nx, nz) = (deck.along, deck.wide);
        self.pushed.clear();
        self.pushed.resize(nx * nz, Vec2::ZERO);
        let mut about: Option<[Vec2; 2]> = None;
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                let marked = self.broken[c][1] > 1.0;
                if !marked || flood_spray::front(deck, pool, i, j).is_none() {
                    continue;
                }
                let flow = Vec2::from(self.flow[c]);
                let (di, dj) = flood_spray::way(self.flow[c]).1;
                let sills = if dj == 0 { &pool.east } else { &pool.south };
                let level = pool.bed[c] + pool.h[c];
                let ahead = (1..=PUSHED).map_while(|k| {
                    let at = i.checked_add_signed(k * di)?;
                    let over = j.checked_add_signed(k * dj)?;
                    (at < nx && over < nz).then_some(over * nx + at)
                });
                let mut last = c;
                let mut open = 0;
                for at in ahead {
                    if !pool.bed[at].is_finite() || sills[last.min(at)] >= level {
                        break;
                    }
                    (last, open) = (at, open + 1);
                }
                let step = dj * nx as isize + di;
                for k in 0..=open {
                    // Less and less up to a wall, and none at it: some are thinner than a tongue is long.
                    let share = if open == PUSHED { open } else { open - k };
                    let push = flow.normalize_or_zero() * (share as f32 / PUSHED as f32);
                    let at = &mut self.pushed[c.wrapping_add_signed(k * step)];
                    if push.length_squared() > at.length_squared() {
                        *at = push;
                    }
                }
                let here = Vec2::new(i as f32, j as f32);
                let ends = here + Vec2::new(di as f32, dj as f32) * open as f32;
                let [low, high] = about.unwrap_or([here; 2]);
                about = Some([low.min(here).min(ends), high.max(here).max(ends)]);
            }
        }
        let Some([low, high]) = about else {
            return;
        };
        let (low, high) = (low - Vec2::ONE, high + Vec2::splat(2.0));
        let column = |i: isize, j: isize| {
            let on = (0..nx as isize).contains(&i) && (0..nz as isize).contains(&j);
            if on {
                self.pushed[j as usize * nx + i as usize]
            } else {
                Vec2::ZERO
            }
        };
        let corner = |i: isize, j: isize| {
            (column(i, j) + column(i - 1, j) + column(i, j - 1) + column(i - 1, j - 1)) * 0.25
        };
        for vertex in laid {
            let [x, _, z] = vertex.pos;
            let (at_x, at_z) = (x / DX - deck.low[0] as f32, z / DX - deck.low[1] as f32);
            if at_x < low.x || at_x > high.x || at_z < low.y || at_z > high.y {
                continue;
            }
            let (i, j) = (at_x.floor() as isize, at_z.floor() as isize);
            let (u, v) = (at_x - i as f32, at_z - j as f32);
            let push = corner(i, j).lerp(corner(i + 1, j), u);
            let push = push.lerp(corner(i, j + 1).lerp(corner(i + 1, j + 1), u), v);
            if push != Vec2::ZERO {
                let by = push * flood_spray::tongue(Vec2::new(x, z), push);
                vertex.pos[0] += by.x;
                vertex.pos[1] -= (up.x * by.x + up.z * by.y) / up.y;
                vertex.pos[2] += by.y;
            }
        }
    }

    /// What lies on a deck's floor.
    fn lay(
        &mut self,
        deck: &Deck,
        pool: &Pool,
        up: Vec3,
        eye: sim::vec3::Vec3,
        out: &mut FloodMesh,
    ) {
        let (from, to) = pool.window;
        let (nx, nz) = (deck.along, deck.wide);
        self.corners.clear();
        self.corners.resize((nx + 1) * (nz + 1), u32::MAX);
        let seen = Vec3::new(eye.x as f32, eye.y as f32, eye.z as f32);

        // Water writes no depth: far to near, or the trough beyond a wave is drawn over its crest.
        for j in inward(0, nz, (eye.z / GRID).floor() as i64 - deck.low[1] as i64) {
            for i in inward(from, to, (eye.x / GRID).floor() as i64 - deck.low[0] as i64) {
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
                let off = Vec2::new(deck.x(i) as f32 - seen.x, deck.z(j) as f32 - seen.z);
                let near = off.length() < FINE_TO;
                let laid = |quad: [u32; 4], cuts: [usize; 2], out: &mut FloodMesh| {
                    if near {
                        fine(quad, cuts, column.roof, seen, out);
                    } else {
                        face_up(quad, &mut out.indices);
                    }
                };
                let aprons = self.aprons((deck, pool, up), (i, j), quad, out);
                for (apron, cuts) in aprons.into_iter().zip(APRON_CUTS) {
                    if let Some(apron) = apron {
                        laid(apron, cuts, out);
                    }
                }
                laid(quad, [FINE; 2], out);
            }
        }
    }

    /// Each column's face, run on under the floors it stops at; NaN where there is none.
    fn faces(&mut self, deck: &Deck, pool: &Pool, calm: Option<&Calm>) {
        let (from, to) = pool.window;
        let (nx, nz) = (deck.along, deck.wide);
        self.face.clear();
        self.face.resize(nx * nz, f32::NAN);
        for j in 0..nz {
            for i in from..to {
                if pool.h[j * nx + i] >= SEEN {
                    self.face[j * nx + i] = flood_calm::face(calm, deck, pool, (i, j));
                }
            }
        }
        self.ramps(deck, pool);
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                if pool.h[c] >= SEEN || pool.bed[c].is_infinite() {
                    continue;
                }
                let mut best = f32::NEG_INFINITY;
                let mut deep = 0.0f32;
                let mut see = |at: usize, sill: f32| {
                    if pool.h[at] >= SEEN && pool.face(at) > sill {
                        best = best.max(self.face[at]);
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

    /// A step between two rooms' water is drawn as a ramp over a metre and more, not as a wall.
    fn ramps(&mut self, deck: &Deck, pool: &Pool) {
        let (from, to) = pool.window;
        let (nx, nz) = (deck.along, deck.wide);
        self.stood.clone_from(&self.face);
        for _ in 0..RAMP_PASSES {
            self.before.clone_from(&self.face);
            for j in 0..nz {
                for i in from..to {
                    let c = j * nx + i;
                    let own = self.before[c];
                    if own.is_nan() {
                        continue;
                    }
                    let (mut sum, mut weight) = (2.0 * own, 2.0);
                    // A dry floor it can run onto counts as its floor: a front slopes down to it.
                    let mut take = |at: usize, sill: f32| {
                        let wet = self.before[at];
                        let face = if wet.is_nan() { pool.bed[at] } else { wet };
                        let open = sill == f32::NEG_INFINITY || own.max(face) > sill;
                        if face.is_finite() && open && (!wet.is_nan() || face < own) {
                            sum += face;
                            weight += 1.0;
                        }
                    };
                    if i > from {
                        take(c - 1, east(deck, pool, c - 1));
                    }
                    if i + 1 < to {
                        take(c + 1, east(deck, pool, c));
                    }
                    if j > 0 {
                        take(c - nx, south(deck, pool, c - nx));
                    }
                    if j + 1 < nz {
                        take(c + nx, south(deck, pool, c));
                    }
                    // Thin water stays thin: its front is not lifted by the deep water behind it.
                    let half = RAMP_SHARE * pool.uy * pool.h[c];
                    self.face[c] = (sum / weight).clamp(self.stood[c] - half, self.stood[c] + half);
                }
            }
        }
    }

    /// Water lies on under a stair, between what stands on either side; whether any runs on one.
    fn under_stairs(&mut self, deck: &Deck, pool: &Pool) -> bool {
        let nx = deck.along;
        let count = deck.under_stairs.len();
        self.met.clear();
        self.met.resize(count, [(usize::MAX, f32::INFINITY); 2]);
        let place = |at: usize| deck.under_stairs.binary_search_by_key(&at, |under| under.0);
        for side in 0..2 {
            for k in 0..count {
                let k = if side == 0 { k } else { count - 1 - k };
                let at = deck.under_stairs[k].0;
                let (i, j) = (at % nx, at / nx);
                let beside = if side == 0 {
                    [
                        (i > pool.window.0).then(|| (at - 1, east(deck, pool, at - 1))),
                        (j > 0).then(|| (at - nx, south(deck, pool, at - nx))),
                    ]
                } else {
                    [
                        (i + 1 < pool.window.1).then(|| (at + 1, east(deck, pool, at))),
                        (j + 1 < deck.wide).then(|| (at + nx, south(deck, pool, at))),
                    ]
                };
                for (from, sill) in beside.into_iter().flatten() {
                    let (water, off) = match place(from) {
                        Ok(under) => self.met[under][side],
                        Err(_) if pool.h[from] >= SEEN => (from, 0.0),
                        Err(_) => continue,
                    };
                    let nearer = off + 1.0 < self.met[k][side].1;
                    if nearer && self.face[water] > sill {
                        self.met[k][side] = (water, off + 1.0);
                    }
                }
            }
        }
        let mut runs = false;
        for (&(at, floor), met) in deck.under_stairs.iter().zip(&self.met) {
            let i = at % nx;
            if i < pool.window.0 || i >= pool.window.1 {
                continue;
            }
            let (mut sum, mut held, mut broken) = (0.0, 0.0, Vec2::ZERO);
            for &(water, off) in met.iter().filter(|met| met.1.is_finite()) {
                sum += self.face[water] / off;
                broken += Vec2::from(self.broken[water]) / off;
                held += 1.0 / off;
            }
            let face = sum / held;
            let under = pool.bed[at] - pool.uy * (deck.columns[at].bed - floor);
            let wet = pool.h[at] >= SEEN;
            if wet && held > 0.0 && face >= pool.bed[at] {
                continue;
            }
            if wet {
                runs = true;
                self.face[at] = f32::NAN;
            }
            if held > 0.0 && face > under && face < pool.bed[at] {
                self.face[at] = face;
                self.broken[at] = (broken / held).into();
            }
        }
        runs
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
            (i + 1 < to).then(|| (c + 1, east(deck, pool, c)))
        } else {
            (i > from).then(|| (c - 1, east(deck, pool, c - 1)))
        };
        let below = if dj == 1 {
            (j + 1 < nz).then(|| (c + nx, south(deck, pool, c)))
        } else {
            (j > 0).then(|| (c - nx, south(deck, pool, c - nx)))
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
                (drawn(far) && self.one(side, far, south(deck, pool, side.min(far)))).then_some(far)
            });
            let by_below = below.filter(|_| if di == 1 { i + 1 < to } else { i > from });
            by_side.or_else(|| {
                by_below.and_then(|(under, _)| {
                    let far = if di == 1 { under + 1 } else { under - 1 };
                    (drawn(far) && self.one(under, far, east(deck, pool, under.min(far))))
                        .then_some(far)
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
        // Corners stay on the lattice where columns share them: `aprons` run on to a thin wall.
        let past = runs_on(deck, (i, j));
        let x = if aside.is_some() {
            line_x
        } else {
            edges[di] - past[di]
        };
        let mut z = if below.is_some() {
            line_z
        } else {
            edges[2 + dj] - past[2 + dj]
        };

        // At her rooms' edges, what stands past an open passage is round it as well.
        let (mut by_x, mut by_z) = ([None; 2], [None; 2]);
        if aside.is_none() {
            by_x = [self.past(c, di), below.and_then(|b| self.past(b.0, di))];
        }
        if below.is_none() {
            by_z = [
                self.past(c, 2 + dj),
                aside.and_then(|a| self.past(a.0, 2 + dj)),
            ];
        }

        let (mut sum, mut deep) = (0.0, 0.0);
        let (mut broken, mut flow) = (Vec2::ZERO, Vec2::ZERO);
        let mut count = 0.0;
        let own = [Some(c), aside.map(|a| a.0), below.map(|b| b.0), across].map(|at| {
            at.map(|at| Beyond {
                face: self.face[at],
                deep: pool.h[at],
                broken: self.broken[at].into(),
                flow: self.flow[at].into(),
            })
        });
        for round in own.into_iter().chain(by_x).chain(by_z).flatten() {
            sum += round.face;
            deep += round.deep;
            broken += round.broken;
            flow += round.flow;
            count += 1.0;
        }
        let face = sum / count;
        // Out to a wall the face runs on as it lies, not up the mean's slope.
        let height = |x: f32, z: f32| (face - up.x * x - up.z * z) / up.y;
        let roof = deck.columns[c].roof - CLEAR;
        z = deck.inside(i + di, height(x, z).min(roof), z);
        let y = height(x, z).min(roof);

        let slope = |a: Option<f32>, b: Option<f32>, sign: f32| match (a, b) {
            (Some(a), Some(b)) => (b - a) * sign / DX,
            _ => 0.0,
        };
        let (sx, sz) = (
            if di == 1 { 1.0 } else { -1.0 },
            if dj == 1 { 1.0 } else { -1.0 },
        );
        let [here, side, low, across] = own.map(|own| own.map(|own| own.face));
        let past = |past: Option<Beyond>| past.map(|past| past.face);
        let side = side.or(past(by_x[0]));
        let low = low.or(past(by_z[0]));
        let across = across.or(past(by_x[1])).or(past(by_z[1]));
        let mean = |one: f32, two: f32, both: bool| if both { (one + two) * 0.5 } else { one };
        let along = mean(
            slope(here, side, sx),
            slope(low, across, sx),
            low.is_some() && across.is_some(),
        );
        let over = mean(
            slope(here, low, sz),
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
            uv: (broken / count).into(),
            uv1: [0, (deep / count / DEEP * f32::from(u16::MAX)) as u16],
        });
        if whole {
            self.corners[key] = made;
        }
        made
    }

    /// The column over the corner from this one, met round the end of the wall beside or before it.
    fn round_end(
        &self,
        (deck, pool, _): On,
        (i, j): (usize, usize),
        (di, dj): (usize, usize),
        wall_beside: bool,
    ) -> Option<(usize, usize)> {
        let step = |at: usize, on: usize, most: usize| {
            let next = if on == 1 { at + 1 } else { at.checked_sub(1)? };
            (next < most).then_some(next)
        };
        let (x, z) = (step(i, di, deck.along)?, step(j, dj, deck.wide)?);
        let own = deck.at(i, j);
        let by = deck.at(
            if wall_beside { i } else { x },
            if wall_beside { z } else { j },
        );
        let round = deck.at(x, z);
        let meets = |a: usize, b: usize, in_z: bool| {
            let sill = if in_z { south } else { east };
            !self.face[b].is_nan() && self.one(a, b, sill(deck, pool, a.min(b)))
        };
        (meets(own, by, wall_beside) && meets(by, round, !wall_beside)).then_some((x, z))
    }

    /// Where an apron before a wall ends: level, or on the face of the water round the wall's end.
    fn run_in_z(
        &mut self,
        on: On,
        column: (usize, usize),
        (di, dj): (usize, usize),
        (from, run): (u32, f32),
        out: &mut FloodMesh,
    ) -> u32 {
        let Some(round) = self.round_end(on, column, (di, dj), false) else {
            return moved(from, 0.0, run, on.2, out);
        };
        let far = self.corner(on.0, on.1, on.2, round, (1 - di, dj), out);
        on_edge(from, far, run.abs() / GRID as f32, out)
    }

    /// As `run_in_z`, beside a wall, and from where the apron round its end leaves off: near, far.
    fn run_in_x(
        &mut self,
        on: On,
        column: (usize, usize),
        (di, dj): (usize, usize),
        (from, beside, run): (u32, u32, f32),
        out: &mut FloodMesh,
    ) -> [u32; 2] {
        let Some(round) = self.round_end(on, column, (di, dj), true) else {
            return [from, moved(from, run, 0.0, on.2, out)];
        };
        let grid = GRID as f32;
        let cut = runs_on(on.0, round)[3 - dj];
        let over = self.corner(on.0, on.1, on.2, round, (di, 1 - dj), out);
        if cut == 0.0 {
            return [from, on_edge(from, over, run.abs() / grid, out)];
        }
        let near = on_edge(from, beside, cut.abs() / grid, out);
        let over = self.run_in_z(on, round, (di, 1 - dj), (over, cut), out);
        [near, on_edge(near, over, run.abs() / grid, out)]
    }

    /// What lies between a column's `quad` and the walls it runs on to: its sides, then its corners.
    fn aprons(
        &mut self,
        on: On,
        column: (usize, usize),
        [a, b, c, d]: [u32; 4],
        out: &mut FloodMesh,
    ) -> [Option<[u32; 4]>; 8] {
        let past = runs_on(on.0, column);
        if past == [0.0; 4] {
            return [None; 8];
        }
        let [west, east, north, south] = past;
        let mut sides = [None; 8];
        for (di, near, far, run) in [(0, a, d, west), (1, b, c, east)] {
            if run == 0.0 {
                continue;
            }
            let [low, low_out] = self.run_in_x(on, column, (di, 0), (near, far, run), out);
            let [high, high_out] = self.run_in_x(on, column, (di, 1), (far, near, run), out);
            let z = |at: u32| out.vertices[at as usize].pos[2];
            // Else those round both its ends meet before it.
            if z(low) < z(high) {
                sides[di] = Some(if di == 0 {
                    [low_out, low, high, high_out]
                } else {
                    [low, low_out, high_out, high]
                });
            }
        }
        if north != 0.0 {
            let west = self.run_in_z(on, column, (0, 0), (a, north), out);
            let east = self.run_in_z(on, column, (1, 0), (b, north), out);
            sides[2] = Some([west, east, b, a]);
        }
        if south != 0.0 {
            let east = self.run_in_z(on, column, (1, 1), (c, south), out);
            let west = self.run_in_z(on, column, (0, 1), (d, south), out);
            sides[3] = Some([d, c, east, west]);
        }
        let mut into = |of: u32, x: f32, z: f32| {
            let [by_x, both, by_z] =
                [(x, 0.0), (x, z), (0.0, z)].map(|(x, z)| moved(of, x, z, on.2, out));
            match (x < 0.0, z < 0.0) {
                (true, true) => [both, by_z, of, by_x],
                (false, true) => [by_z, both, by_x, of],
                (false, false) => [of, by_x, both, by_z],
                (true, false) => [by_x, of, by_z, both],
            }
        };
        let corners = [
            (a, west, north),
            (b, east, north),
            (c, east, south),
            (d, west, south),
        ];
        for (slot, (of, x, z)) in corners.into_iter().enumerate() {
            if x != 0.0 && z != 0.0 {
                sides[4 + slot] = Some(into(of, x, z));
            }
        }
        sides
    }
}

/// A deck, its water and the way up.
type On<'a> = (&'a Deck, &'a Pool, Vec3);

/// Metres a column's water runs past its lattice lines, to a wall thinner than the column it fills.
pub(crate) fn runs_on(deck: &Deck, (i, j): (usize, usize)) -> [f32; 4] {
    let (at, half) = (deck.at(i, j), GRID * 0.5);
    let filled = |there: bool, beside: usize| there && deck.columns[beside].bed.is_nan();
    let edges = &deck.columns[at].edges;
    let past = |side: usize, line: f64| edges[side] - line as f32;
    [
        filled(i > 0, at.wrapping_sub(1)).then(|| past(0, deck.x(i) - half).min(0.0)),
        filled(i + 1 < deck.along, at + 1).then(|| past(1, deck.x(i) + half).max(0.0)),
        filled(j > 0, at.wrapping_sub(deck.along)).then(|| past(2, deck.z(j) - half).min(0.0)),
        filled(j + 1 < deck.wide, at + deck.along).then(|| past(3, deck.z(j) + half).max(0.0)),
    ]
    .map(|past| past.unwrap_or(0.0))
}

/// A corner again, so far off in x and z on level water.
fn moved(from: u32, x: f32, z: f32, up: Vec3, out: &mut FloodMesh) -> u32 {
    let mut corner = out.vertices[from as usize];
    corner.pos[0] += x;
    corner.pos[1] -= (up.x * x + up.z * z) / up.y;
    corner.pos[2] += z;
    out.vertices.push(corner);
    out.vertices.len() as u32 - 1
}

/// The share `t` of the way along the edge between two corners, as `fine` rounds it.
fn on_edge(from: u32, to: u32, t: f32, out: &mut FloodMesh) -> u32 {
    let [one, two] = [from, to].map(|at| out.vertices[at as usize]);
    let (a, b) = (Vec3::from(one.pos), Vec3::from(two.pos));
    let rise = |corner: &DrawVertex| {
        let normal = Vec3::from(corner.normal);
        -(normal.x * (b.x - a.x) + normal.z * (b.z - a.z)) / normal.y
    };
    let mut made = if t < 0.5 { one } else { two };
    made.pos = a.lerp(b, t).into();
    made.pos[1] = eased(a.y, b.y, [rise(&one), rise(&two)], t);
    let normal = Vec3::from(one.normal).lerp(two.normal.into(), t);
    made.normal = normal.normalize_or(Vec3::Y).into();
    out.vertices.push(made);
    out.vertices.len() as u32 - 1
}

/// Cuts an apron has in x and in z: as its column's along the wall, none across.
const APRON_CUTS: [[usize; 2]; 8] = [
    [1, FINE],
    [1, FINE],
    [FINE, 1],
    [FINE, 1],
    [1, 1],
    [1, 1],
    [1, 1],
    [1, 1],
];

/// Wound to face up: x along her, z to starboard.
fn face_up([a, b, c, d]: [u32; 4], indices: &mut Vec<u32>) {
    indices.extend_from_slice(&[a, d, c, a, c, b]);
}

/// Between two heights with these rises over the whole way, no further past either than a wave is.
fn eased(from: f32, to: f32, rises: [f32; 2], t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    let past = CREST + 0.3 * (to - from).abs();
    let y = from * (2.0 * t3 - 3.0 * t2 + 1.0)
        + rises[0] * (t3 - 2.0 * t2 + t)
        + to * (3.0 * t2 - 2.0 * t3)
        + rises[1] * (t3 - t2);
    y.clamp(from.min(to) - past, from.max(to) + past)
}

/// A face cut so often in x and in z, and rounded, for its own waves to stand on (ADR 0312).
fn fine(quad: [u32; 4], cuts: [usize; 2], roof: f32, eye: Vec3, out: &mut FloodMesh) {
    let corners = quad.map(|at| out.vertices[at as usize]);
    let place = |k: usize| Vec3::from(corners[k].pos);
    // How much the face rises from one corner on the way to another, by its lean there.
    let rise = |at: usize, from: usize, to: usize| {
        let (normal, way) = (Vec3::from(corners[at].normal), place(to) - place(from));
        -(normal.x * way.x + normal.z * way.z) / normal.y
    };
    let edge = |from: usize, to: usize, t: f32| {
        let rises = [rise(from, from, to), rise(to, from, to)];
        eased(place(from).y, place(to).y, rises, t)
    };
    let first = out.vertices.len() as u32;
    let [over, down] = cuts.map(|cuts| cuts as u32);
    let side = over + 1;
    for row in 0..=down {
        let v = row as f32 / down as f32;
        for along in 0..side {
            let u = along as f32 / over as f32;
            let shares = [(1.0 - u) * (1.0 - v), u * (1.0 - v), u * v, (1.0 - u) * v];
            let mean = |of: &dyn Fn(&DrawVertex) -> Vec3| {
                let parts = corners.iter().zip(shares);
                parts
                    .map(|(corner, share)| of(corner) * share)
                    .sum::<Vec3>()
            };
            let mut at = mean(&|c| c.pos.into());
            let far = Vec2::new(at.x - eye.x, at.z - eye.z).length();
            let holds = 1.0 - smoothstep(FINE_WHOLE, FINE_TO - GRID as f32, far);
            // The four edges' curves, less what each is counted twice by (Coons).
            let round = (1.0 - v) * edge(0, 1, u)
                + v * edge(3, 2, u)
                + (1.0 - u) * edge(0, 3, v)
                + u * edge(1, 2, v)
                - at.y;
            at.y += (round - at.y) * holds;
            let clear = ((roof - at.y) / UNDER_ROOF).clamp(0.0, 1.0);
            let apart = smoothstep(EYE_CLEAR.0, EYE_CLEAR.1, at.distance(eye));
            let waves = holds * clear * apart;
            let flow = mean(&|c| Vec3::from_slice(&c.tangent) * c.tangent[3]);
            let speed = flow.length();
            let way = if speed > 1e-3 { flow / speed } else { Vec3::X };
            let broken = mean(&|c| Vec3::new(c.uv[0], c.uv[1], f32::from(c.uv1[1])));
            out.vertices.push(DrawVertex {
                pos: at.into(),
                normal: mean(&|c| c.normal.into()).normalize_or(Vec3::Y).into(),
                tangent: [way.x, 0.0, way.z, if speed > 1e-3 { speed } else { 0.0 }],
                uv: [broken.x, broken.y],
                uv1: [(waves * f32::from(u16::MAX)) as u16, broken.z as u16],
            });
        }
    }
    // Far to near here too: a trough beyond a wave would lie over its crest.
    let middle = (place(0) + place(2)) * 0.5;
    let toward = |back: bool, k: u32, of: u32| if back { of - 1 - k } else { k };
    for row in 0..down {
        let row = toward(eye.z < middle.z, row, down);
        for along in 0..over {
            let along = toward(eye.x < middle.x, along, over);
            let a = first + row * side + along;
            face_up([a, a + 1, a + side + 1, a + side], &mut out.indices);
        }
    }
}

/// The sill between a column and the next in x; a stair's strings part only what runs on it.
fn east(deck: &Deck, pool: &Pool, at: usize) -> f32 {
    sill(deck, pool, pool.east[at], at * 2)
}

fn south(deck: &Deck, pool: &Pool, at: usize) -> f32 {
    sill(deck, pool, pool.south[at], at * 2 + 1)
}

fn sill(deck: &Deck, pool: &Pool, sill: f32, face: usize) -> f32 {
    if sill == f32::NEG_INFINITY {
        return sill;
    }
    let strung = deck.strung.binary_search_by_key(&face, |strung| strung.0);
    strung.map_or(sill, |k| sill - pool.uy * deck.strung[k].1)
}

/// `from..to` from both its ends in to `eye`, which is last.
fn inward(from: usize, to: usize, eye: i64) -> impl Iterator<Item = usize> {
    let eye = eye.clamp(from as i64, to as i64) as usize;
    (from..eye).chain((eye..to).rev())
}

/// Metres from the eye to the deck, squared.
fn away(deck: &Deck, eye: sim::vec3::Vec3) -> f64 {
    let off = |at: f64, low: i32, count: usize| {
        let low = low as f64 * GRID;
        (low - at).max(at - low - count as f64 * GRID).max(0.0)
    };
    let (x, z) = (
        off(eye.x, deck.low[0], deck.along),
        off(eye.z, deck.low[1], deck.wide),
    );
    let y = eye.y - deck.floor;
    x * x + y * y + z * z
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip 8 by 3, its middle columns under a stair 2 m up, `deep` m of water on the rest.
    fn under_a_stair(deep: f32, stair: f32) -> FloodMesher {
        let (along, wide) = (8, 3);
        let column = crate::flood_plan::Column {
            bed: 0.0,
            roof: 3.0,
            hole: false,
            edges: [0.0; 4],
        };
        let mut deck = Deck {
            cell: 0,
            low: [0, 0],
            along,
            wide,
            floor: 0.0,
            top: 3.0,
            columns: vec![column; along * wide],
            under_stairs: Vec::new(),
            stairs: Vec::new(),
            east: vec![f32::NEG_INFINITY; along * wide],
            south: vec![f32::NEG_INFINITY; along * wide],
            strung: Vec::new(),
            ribs: Vec::new(),
        };
        let mut pool = Pool::new(along * wide);
        pool.bed.fill(0.0);
        pool.h.fill(deep);
        pool.window = (0, along);
        pool.uy = 1.0;
        pool.awake = true;
        for at in (0..along * wide).filter(|at| (2..6).contains(&(at % along))) {
            deck.columns[at].bed = stair;
            deck.under_stairs.push((at, 0.0));
            pool.bed[at] = stair;
            pool.h[at] = 0.0;
        }
        let mut mesher = FloodMesher::default();
        mesher.faces(&deck, &pool, None);
        mesher.broken.resize(along * wide, [0.0; 2]);
        mesher.under_stairs(&deck, &pool);
        mesher
    }

    /// Two rooms 2 m long and 4 columns wide, meeting at x 2 with water at 0.3 and 0.8 m.
    fn edges_where_they_meet(sill: f32) -> [Vec<[f32; 3]>; 2] {
        let (along, wide) = (8, 4);
        let column = crate::flood_plan::Column {
            bed: 0.0,
            roof: 3.0,
            hole: false,
            edges: [0.0; 4],
        };
        let rooms = [(0, 0.3), (1, 0.8)].map(|(room, deep)| {
            let mut deck = Deck {
                cell: room,
                low: [(room * along) as i32, 0],
                along,
                wide,
                floor: 0.0,
                top: 3.0,
                columns: vec![column; along * wide],
                under_stairs: Vec::new(),
                stairs: Vec::new(),
                east: vec![f32::NEG_INFINITY; along * wide],
                south: vec![f32::NEG_INFINITY; along * wide],
                strung: Vec::new(),
                ribs: vec![[9.0; 2]; (along + 1) * crate::flood_plan::RIBS],
            };
            for at in 0..along * wide {
                let (x, z) = ((room * along + at % along) as f32, (at / along) as f32);
                deck.columns[at].edges = [x, x + 1.0, z, z + 1.0].map(|k| k * GRID as f32);
            }
            let mut pool = Pool::new(along * wide);
            pool.bed.fill(0.0);
            pool.h.fill(deep);
            pool.window = (0, along);
            pool.uy = 1.0;
            pool.awake = true;
            (deck, pool)
        });
        let near: Vec<_> = (0..2).map(|k| (k, &rooms[k].0, &rooms[k].1)).collect();
        let links: Vec<Link> = (0..wide)
            .map(|row| Link {
                opening: 0,
                from: (0, row * along + along - 1),
                to: (1, row * along),
                axis: 0,
                sill,
                head: 3.0,
            })
            .collect();
        let eye = sim::vec3::Vec3::new(40.0, 1.6, 0.0);
        let mut mesher = FloodMesher::default();
        mesher.read.resize_with(2, Read::default);
        for (at, &(_, deck, pool)) in near.iter().enumerate() {
            mesher.stand(deck, pool, Vec3::Y, eye);
            mesher.read[at].deck = at;
            mesher.swap(at);
        }
        mesher.meet(&near, links.iter());
        [0, 1].map(|at| {
            let mut out = FloodMesh::default();
            mesher.swap(at);
            mesher.laying = at;
            mesher.deck(near[at].1, near[at].2, (Vec3::Y, eye), false, &mut out);
            mesher.swap(at);
            let meets = out
                .vertices
                .iter()
                .filter(|v| (v.pos[0] - 2.0).abs() < 1e-4);
            let mut edge: Vec<[f32; 3]> = meets.map(|v| v.pos).collect();
            edge.sort_by(|a, b| a[2].total_cmp(&b[2]));
            edge
        })
    }

    #[test]
    fn two_rooms_water_meets_at_one_height_through_an_open_passage() {
        let [one, other] = edges_where_they_meet(0.0);
        assert_eq!(one.len(), 8, "two corners a row");
        assert_eq!(one, other);
        assert!(one.iter().all(|at| (at[1] - 0.55).abs() < 1e-4), "{one:?}");
        let [low, high] = edges_where_they_meet(1.0);
        assert!(low.iter().all(|at| (at[1] - 0.3).abs() < 1e-4), "{low:?}");
        assert!(high.iter().all(|at| (at[1] - 0.8).abs() < 1e-4), "{high:?}");
    }

    /// Water so deep by column about two thin walls: x 1.06 on at z 0.84 to 0.90, z 0.90 on at x 1.85.
    fn about_thin_walls(depth: impl Fn(usize, usize) -> f32) -> FloodMesh {
        let (side, grid) = (8, GRID as f32);
        let column = crate::flood_plan::Column {
            bed: 0.0,
            roof: 3.0,
            hole: false,
            edges: [0.0; 4],
        };
        let mut deck = Deck {
            cell: 0,
            low: [0, 0],
            along: side,
            wide: side,
            floor: 0.0,
            top: 3.0,
            columns: vec![column; side * side],
            under_stairs: Vec::new(),
            stairs: Vec::new(),
            east: vec![f32::NEG_INFINITY; side * side],
            south: vec![f32::NEG_INFINITY; side * side],
            strung: Vec::new(),
            ribs: vec![[9.0; 2]; (side + 1) * crate::flood_plan::RIBS],
        };
        let mut pool = Pool::new(side * side);
        pool.bed.fill(0.0);
        pool.window = (0, side);
        pool.uy = 1.0;
        pool.awake = true;
        for (i, j) in (0..side).flat_map(|i| (0..side).map(move |j| (i, j))) {
            let (at, x, z) = (deck.at(i, j), i as f32, j as f32);
            deck.columns[at].edges = [x, x + 1.0, z, z + 1.0].map(|k| k * grid);
            pool.h[at] = depth(i, j);
        }
        for i in 4..side {
            let (own, north, south) = (deck.at(i, 3), deck.at(i, 2), deck.at(i, 4));
            deck.columns[own].bed = f32::NAN;
            pool.bed[own] = f32::INFINITY;
            pool.h[own] = 0.0;
            deck.columns[north].edges[3] = 0.86;
            deck.columns[south].edges[2] = 0.88;
            deck.south[north] = f32::INFINITY;
            deck.south[own] = f32::INFINITY;
        }
        for j in 4..side {
            let (own, west) = (deck.at(7, j), deck.at(6, j));
            deck.columns[own].bed = f32::NAN;
            pool.bed[own] = f32::INFINITY;
            pool.h[own] = 0.0;
            deck.columns[west].edges[1] = 1.87;
            deck.east[west] = f32::INFINITY;
        }
        let end = deck.at(3, 3);
        deck.columns[end].edges[1] = 1.08;
        deck.east[end] = f32::INFINITY;
        pool.east.clone_from(&deck.east);
        pool.south.clone_from(&deck.south);

        let mut mesher = FloodMesher::default();
        let (eye, mut out) = (sim::vec3::Vec3::new(40.0, 1.6, 0.0), FloodMesh::default());
        mesher.stand(&deck, &pool, Vec3::Y, eye);
        mesher.deck(&deck, &pool, (Vec3::Y, eye), false, &mut out);
        out
    }

    /// Ship y of each face over or under a place.
    fn faces_at(mesh: &FloodMesh, at: Vec2) -> Vec<f32> {
        let place = |of: u32| Vec3::from(mesh.vertices[of as usize].pos);
        let found = mesh.indices.chunks(3).filter_map(|of| {
            let [a, b, c] = [place(of[0]), place(of[1]), place(of[2])];
            let turn = |p: Vec3, q: Vec3| {
                Vec2::new(q.x - p.x, q.z - p.z).perp_dot(at - Vec2::new(p.x, p.z))
            };
            let turns = [turn(b, c), turn(c, a), turn(a, b)];
            let whole: f32 = turns.iter().sum();
            let shares = turns.map(|turn| turn / whole);
            let holds = whole != 0.0 && shares.iter().all(|share| *share >= -1e-4);
            holds.then(|| a.y * shares[0] + b.y * shares[1] + c.y * shares[2])
        });
        found.collect()
    }

    #[test]
    fn no_floor_is_bare_between_water_and_a_wall_thinner_than_a_column() {
        // Deeper to one side, so a corner two columns do not share would part them.
        let mesh = about_thin_walls(|i, j| 0.3 + 0.05 * i as f32 + 0.02 * j as f32);
        for (i, j) in (0..95).flat_map(|i| (0..95).map(move |j| (i, j))) {
            let at = Vec2::new(0.01 + 0.02 * i as f32, 0.01 + 0.02 * j as f32);
            let walled = at.x > 1.06 && (0.84..0.90).contains(&at.y);
            let past = at.x > 1.85 && at.y > 0.84;
            let bare = faces_at(&mesh, at).is_empty();
            assert!(walled || past || !bare, "bare at {at}");
        }
    }

    #[test]
    fn water_round_a_thin_walls_end_is_one_face_from_the_high_side_to_the_low() {
        let mesh = about_thin_walls(|_, j| [1.0, 0.65, 0.3][(j.max(2) - 2).min(2)]);
        for (i, j) in (0..14).flat_map(|i| (0..19).map(move |j| (i, j))) {
            let at = Vec2::new(0.785 + 0.02 * i as f32, 0.695 + 0.02 * j as f32);
            // As far as the wall's own thickness off its end, where nothing hides the water.
            let beside = Vec2::new(at.x.min(0.995), at.y);
            let (here, low) = (faces_at(&mesh, at), faces_at(&mesh, beside));
            let walled = at.x > 1.06 && (0.84..0.90).contains(&at.y);
            let apart = |faces: &[f32]| {
                let most = faces.iter().fold(f32::MIN, |a, b| a.max(*b));
                most - faces.iter().fold(f32::MAX, |a, b| a.min(*b))
            };
            assert!(walled || apart(&here) < 0.02, "at {at}: {here:?}");
            let steps = if at.x < 1.02 { here[0] - low[0] } else { 0.0 };
            assert!(steps.abs() < 0.06, "a step at {at}: {here:?} by {low:?}");
        }
    }

    #[test]
    fn water_lies_on_under_a_stair_and_not_through_its_steps() {
        let open = under_a_stair(0.3, 2.0);
        assert!(open.face.iter().all(|face| (face - 0.3).abs() < 1e-5));
        let low = under_a_stair(0.3, 0.2);
        assert!(low.face[4].is_nan(), "its steps stand out of the water");
        assert!(under_a_stair(0.0, 2.0).face[4].is_nan(), "a dry floor");
    }

    #[test]
    fn a_column_near_the_eye_is_rounded_and_meets_the_next_without_a_crack() {
        let corner = |x: f32, z: f32, y: f32, lean: f32| DrawVertex {
            pos: [x, y, z],
            normal: Vec3::new(-lean, 1.0, 0.0).normalize().into(),
            tangent: [1.0, 0.0, 0.0, 0.5],
            uv: [0.0; 2],
            uv1: [0, 0],
        };
        // A crest between two columns: up to x 0.25, down from it.
        let (heights, leans) = ([0.0, 0.05, 0.0], [0.2, 0.0, -0.2]);
        let made = |eye: Vec3| {
            let mut out = FloodMesh::default();
            let mut halves = Vec::new();
            for k in 0..2 {
                let first = out.vertices.len() as u32;
                for (i, z) in [(k, 0.0), (k + 1, 0.0), (k + 1, 0.25), (k, 0.25)] {
                    let x = i as f32 * 0.25;
                    out.vertices.push(corner(x, z, heights[i], leans[i]));
                }
                let from = out.vertices.len();
                fine(
                    std::array::from_fn(|n| first + n as u32),
                    [FINE; 2],
                    9.0,
                    eye,
                    &mut out,
                );
                halves.push(out.vertices[from..].to_vec());
            }
            halves
        };
        let near = made(Vec3::new(0.25, 1.6, 0.0));
        for row in 0..=FINE {
            let (one, next) = (near[0][row * (FINE + 1) + FINE], near[1][row * (FINE + 1)]);
            assert_eq!(one.pos, next.pos);
            assert_eq!(one.uv1, next.uv1);
        }
        assert!(near[0][FINE / 2].pos[1] > 0.026, "rounded over its middle");
        assert_eq!(near[0][0].uv1[0], u16::MAX, "its waves stand whole");
        let edge = made(Vec3::new(FINE_TO + 0.2, 1.6, 0.0));
        assert_eq!(edge[0][0].uv1[0], 0, "none where the coarse face begins");
        assert!(
            (edge[0][2].pos[1] - 0.025).abs() < 1e-3,
            "nor rounded there"
        );
    }

    #[test]
    fn only_a_floods_front_is_marked_past_whole_stir() {
        use crate::flood_spray::tests::{room, SIDE};
        let marked = |deck: &Deck, pool: &Pool| -> Vec<usize> {
            let mut mesher = FloodMesher::default();
            let eye = sim::vec3::Vec3::new(1.5, 1.6, 1.5);
            mesher.stand(deck, pool, Vec3::Y, eye);
            let past = |&at: &usize| mesher.broken[at][1] > 1.0;
            (0..SIDE * SIDE).filter(past).map(|at| at % SIDE).collect()
        };
        let (deck, mut pool) = room([1.5, 0.0]);
        pool.stir.fill(1.4);
        assert!(marked(&deck, &pool).is_empty(), "no floor is dry");
        for at in (0..SIDE * SIDE).filter(|at| at % SIDE > 5) {
            pool.h[at] = 0.0;
        }
        let at = marked(&deck, &pool);
        assert!(!at.is_empty() && at.iter().all(|i| (4..=5).contains(i)));
        pool.u.fill(0.2);
        assert!(marked(&deck, &pool).is_empty(), "it only creeps");
    }

    #[test]
    fn the_slow_column_that_leads_a_front_is_as_much_its_front() {
        use crate::flood_spray::tests::{room, SIDE};
        let (deck, mut pool) = room([1.5, 0.0]);
        for at in 0..SIDE * SIDE {
            match at % SIDE {
                4 => pool.u[at] = 0.6,
                5 => (pool.h[at], pool.u[at]) = (0.01, 0.0),
                6.. => pool.h[at] = 0.0,
                _ => {}
            }
        }
        let (row, eye) = (SIDE * (SIDE / 2), sim::vec3::Vec3::new(1.5, 1.6, 1.5));
        assert!(flood_spray::front(&deck, &pool, 5, SIDE / 2).is_none());
        let mut mesher = FloodMesher::default();
        mesher.stand(&deck, &pool, Vec3::Y, eye);
        let [behind, leads] = [4, 5].map(|i| mesher.broken[row + i][1]);
        assert!(behind > 1.0 && leads == behind, "{behind} then {leads}");
        assert!(mesher.broken[row + 6][1] <= 1.0, "a dry floor is none");
    }

    fn laid_and_run_on(leads: usize) -> [FloodMesh; 2] {
        use crate::flood_spray::tests::{room, SIDE};
        let (mut deck, mut pool) = room([1.5, 0.0]);
        deck.ribs = vec![[9.0; 2]; (SIDE + 1) * crate::flood_plan::RIBS];
        for at in (0..SIDE * SIDE).filter(|at| at % SIDE > leads) {
            pool.h[at] = 0.0;
        }
        let eye = sim::vec3::Vec3::new(1.5, 1.6, 1.5);
        let mut mesher = FloodMesher::default();
        mesher.stand(&deck, &pool, Vec3::Y, eye);
        let mut still = FloodMesh::default();
        mesher.lay(&deck, &pool, Vec3::Y, eye, &mut still);
        let mut runs = still.clone();
        mesher.run_on(&deck, &pool, Vec3::Y, &mut runs.vertices);
        [still, runs]
    }

    #[test]
    fn a_front_runs_on_in_tongues_that_do_not_fold() {
        let [still, runs] = laid_and_run_on(4);
        let pairs = still.vertices.iter().zip(&runs.vertices);
        let on: Vec<f32> = pairs.map(|(a, b)| b.pos[0] - a.pos[0]).collect();
        let most = on.iter().copied().fold(0.0, f32::max);
        assert!((0.1..0.3).contains(&most), "{most}");
        assert!(on.iter().all(|&by| by >= 0.0), "none is pulled back");
        let faces = |mesh: &FloodMesh| -> Vec<f32> {
            let at = |k: u32| Vec3::from(mesh.vertices[k as usize].pos);
            let face = |of: &[u32]| (at(of[1]) - at(of[0])).cross(at(of[2]) - at(of[0])).y;
            mesh.indices.chunks(3).map(face).collect()
        };
        for (was, is) in faces(&still).into_iter().zip(faces(&runs)) {
            assert!(was < 1e-6 || is > 0.0, "a face of {was} is {is}");
        }
    }

    #[test]
    fn a_front_does_not_run_on_through_the_wall_before_it() {
        use crate::flood_spray::tests::SIDE;
        let wall = (SIDE - 1) as f32 * GRID as f32;
        for leads in 2..SIDE - 1 {
            let [still, runs] = laid_and_run_on(leads);
            for (was, is) in still.vertices.iter().zip(&runs.vertices) {
                let through = is.pos[0] > wall + 0.02 && is.pos[0] > was.pos[0] + 1e-4;
                assert!(!through, "led by {leads}: {} to {}", was.pos[0], is.pos[0]);
            }
        }
    }

    #[test]
    fn columns_are_laid_from_the_farthest_to_the_eyes_own() {
        for eye in [-5, 0, 3, 7, 10, 40] {
            let laid: Vec<usize> = inward(2, 10, eye).collect();
            let mut all = laid.clone();
            all.sort_unstable();
            assert_eq!(all, (2..10).collect::<Vec<_>>(), "each once, eye {eye}");
            let off = |at: usize| (at as i64 - eye).abs();
            for side in [true, false] {
                let on: Vec<i64> = laid
                    .iter()
                    .filter(|&&at| ((at as i64) < eye) == side)
                    .map(|&at| off(at))
                    .collect();
                assert!(on.is_sorted_by(|a, b| a > b), "eye {eye}: {laid:?}");
            }
        }
    }
}
