//! One deck's shallow water, stepped with its momentum kept (Stelling & Duinmeijer 2003, ADR 0159).

use crate::flood_plan::{Deck, GRID};
use crate::maths::GRAVITY_F64;

pub(crate) const G: f32 = GRAVITY_F64 as f32;
pub(crate) const DX: f32 = GRID as f32;
/// Manning's, for planks and lino.
pub(crate) const ROUGHNESS: f32 = 0.018;
/// Metres: thinner does not run.
pub(crate) const FILM: f32 = 0.0015;
/// Metres: thinner is not drawn.
pub const SEEN: f32 = 0.004;
/// m/s.
pub(crate) const FASTEST: f32 = 5.0;
/// Seconds foam and choppiness last.
const FOAM_LASTS: f32 = 2.0;
const STIR_LASTS: f32 = 6.0;
/// m/s over which running water breaks white, where it runs faster than its waves.
const WHITENS: f32 = 1.6;
/// How steep a face stands before it breaks, metres a metre.
const BREAKS_AT: f32 = 0.28;
/// Per second, towards how white it is to be.
const WHITENS_AT: f32 = 4.0;
const WHITE_MOST: f32 = 0.85;
/// Of what breaks, how much shows white: more, and one swimmer lays a carpet down a corridor.
const WHITE_SHARE: f32 = 0.6;
const SPILLS_UNDER: f32 = 0.4;
const SPILLS_DEEP: f32 = 0.6;
/// m/s the mark water leaves on a wall sinks at; seconds a floor takes to dry.
const MARK_SINKS: f32 = 0.006;
pub const DRIES: f32 = 150.0;
/// Of a floor's wetness, what each column further from the water loses: it laps ahead of its edge.
const LAPS_LESS: f32 = 0.3;
/// Metres a plunge's spray reaches, and up what it strikes: after the softest and the hardest.
const SPRAY_REACH: [f32; 2] = [0.9, 2.2];
const SPRAY_HIGH: [f32; 2] = [0.4, 1.3];

/// A deck's water by column. Elevations are metres along the world's up from her origin.
pub struct Pool {
    pub h: Vec<f32>,
    /// Through the east and the south face of each column, m/s.
    pub u: Vec<f32>,
    pub v: Vec<f32>,
    pub foam: Vec<f32>,
    pub stir: Vec<f32>,
    /// Ship y the water has wet the walls to, and how wet the floor still is.
    pub mark: Vec<f32>,
    pub damp: Vec<f32>,
    /// Elevations of the floor, and of what parts a column from the next in x and in z.
    pub bed: Vec<f32>,
    pub east: Vec<f32>,
    pub south: Vec<f32>,
    /// The elevation a column's face is held to; NaN where it moves freely.
    pub held: Vec<f32>,
    /// Depth by the sim's level.
    pub target: Vec<f32>,
    /// What has run into a held column since it was last asked, metres of depth.
    pub fell: Vec<f32>,
    qx: Vec<f32>,
    qz: Vec<f32>,
    next_u: Vec<f32>,
    next_v: Vec<f32>,
    /// Columns along her worked out: from, to.
    pub window: (usize, usize),
    pub awake: bool,
    /// The world's up along hers.
    pub uy: f32,
}

impl Pool {
    pub fn new(count: usize) -> Pool {
        let zeros = || vec![0.0f32; count];
        Pool {
            h: zeros(),
            u: zeros(),
            v: zeros(),
            foam: zeros(),
            stir: zeros(),
            mark: vec![f32::NEG_INFINITY; count],
            damp: zeros(),
            bed: vec![f32::INFINITY; count],
            east: zeros(),
            south: zeros(),
            held: vec![f32::NAN; count],
            target: zeros(),
            fell: zeros(),
            qx: zeros(),
            qz: zeros(),
            next_u: zeros(),
            next_v: zeros(),
            window: (0, 0),
            awake: false,
            uy: 1.0,
        }
    }

    pub fn free(&self, at: usize) -> bool {
        self.held[at].is_nan() && self.bed[at].is_finite()
    }

    /// Elevation of its face.
    pub fn face(&self, at: usize) -> f32 {
        self.bed[at] + self.uy * self.h[at]
    }

    pub fn within(&self, deck: &Deck, at: usize) -> bool {
        let i = at % deck.along;
        self.awake && i >= self.window.0 && i < self.window.1 && self.bed[at].is_finite()
    }

    /// Depth that flows over the face between two columns, read upstream.
    fn over(&self, a: usize, b: usize, sill: f32, speed: f32) -> f32 {
        let foot = self.bed[a].max(self.bed[b]).max(sill);
        if foot.is_infinite() && foot > 0.0 {
            return 0.0;
        }
        let from = if speed > 0.0 { a } else { b };
        ((self.face(from) - foot) / self.uy).max(0.0)
    }

    pub fn step(&mut self, deck: &Deck, dt: f32) {
        let (from, to) = self.window;
        let (nx, nz) = (deck.along, deck.wide);
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                self.qx[c] = if i + 1 < to && self.u[c] != 0.0 {
                    self.u[c] * self.over(c, c + 1, self.east[c], self.u[c])
                } else {
                    0.0
                };
                self.qz[c] = if j + 1 < nz && self.v[c] != 0.0 {
                    self.v[c] * self.over(c, c + nx, self.south[c], self.v[c])
                } else {
                    0.0
                };
            }
        }

        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                let ways = Around {
                    west: i > from,
                    east: i + 1 < to,
                    north: j > 0,
                    south: j + 1 < nz,
                };
                self.next_u[c] = if ways.east {
                    self.speed(c, 1, nx, self.east[c], ways, dt, true)
                } else {
                    0.0
                };
                self.next_v[c] = if ways.south {
                    self.speed(c, nx, 1, self.south[c], ways, dt, false)
                } else {
                    0.0
                };
            }
        }
        std::mem::swap(&mut self.u, &mut self.next_u);
        std::mem::swap(&mut self.v, &mut self.next_v);
        self.move_water(deck, dt);
    }

    /// The new speed over the face from `c` to `c + on`; `aside` is the step across the way it goes.
    #[expect(clippy::too_many_arguments, reason = "one loop's two calls")]
    fn speed(
        &self,
        c: usize,
        on: usize,
        aside: usize,
        sill: f32,
        ways: Around,
        dt: f32,
        along: bool,
    ) -> f32 {
        let e = c + on;
        let foot = self.bed[c].max(self.bed[e]).max(sill);
        if foot == f32::INFINITY {
            return 0.0;
        }
        let (here, there) = (self.face(c), self.face(e));
        let deep = (here.max(there) - foot) / self.uy;
        if deep <= FILM {
            return 0.0;
        }
        let (speeds, flows, crossing) = if along {
            (&self.u, &self.qx, &self.qz)
        } else {
            (&self.v, &self.qz, &self.qx)
        };
        let (behind, left, right) = if along {
            (ways.west, ways.north, ways.south)
        } else {
            (ways.north, ways.west, ways.east)
        };
        let old = speeds[c];
        let mean = (0.5 * (self.h[c] + self.h[e])).max(0.01);
        let mut turn = 0.0;
        let ahead = 0.5 * (flows[c] + flows[e]);
        if ahead < 0.0 {
            turn += ahead * (speeds[e] - old);
        }
        if behind {
            let after = 0.5 * (flows[c - on] + flows[c]);
            if after > 0.0 {
                turn -= after * (speeds[c - on] - old);
            }
        }
        if left {
            let in_ = 0.5 * (crossing[c - aside] + crossing[e - aside]);
            if in_ > 0.0 {
                turn -= in_ * (speeds[c - aside] - old);
            }
        }
        if right {
            let in_ = 0.5 * (crossing[c] + crossing[e]);
            if in_ < 0.0 {
                turn += in_ * (speeds[c + aside] - old);
            }
        }
        let slope = (there.max(foot) - here.max(foot)) / DX;
        let pushed = old - dt * (G * slope + turn / (mean * DX));
        let drag = dt * G * ROUGHNESS * ROUGHNESS * pushed.abs() / (deep * deep.cbrt());
        (pushed / (1.0 + drag)).clamp(-FASTEST, FASTEST)
    }

    /// Each column's depth by what runs in and out, never more out than it holds.
    fn move_water(&mut self, deck: &Deck, dt: f32) {
        let (from, to) = self.window;
        let (nx, nz) = (deck.along, deck.wide);
        let share = dt / DX;
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                self.qx[c] = if i + 1 < to && self.u[c] != 0.0 {
                    self.u[c] * self.over(c, c + 1, self.east[c], self.u[c])
                } else {
                    0.0
                };
                self.qz[c] = if j + 1 < nz && self.v[c] != 0.0 {
                    self.v[c] * self.over(c, c + nx, self.south[c], self.v[c])
                } else {
                    0.0
                };
            }
        }
        let out_of = |pool: &Pool, i: usize, j: usize| {
            let c = j * nx + i;
            let mut out = pool.qx[c].max(0.0) + pool.qz[c].max(0.0);
            if i > from {
                out -= pool.qx[c - 1].min(0.0);
            }
            if j > 0 {
                out -= pool.qz[c - nx].min(0.0);
            }
            out * share
        };
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                let out = out_of(self, i, j);
                // A held column gives what it is asked for: the sim's water stands behind it.
                self.next_u[c] = if out > self.h[c] && self.held[c].is_nan() {
                    self.h[c] / out
                } else {
                    1.0
                };
            }
        }
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                let (q, r) = (self.qx[c], self.qz[c]);
                if q != 0.0 {
                    self.qx[c] = q * self.next_u[if q > 0.0 { c } else { c + 1 }];
                }
                if r != 0.0 {
                    self.qz[c] = r * self.next_u[if r > 0.0 { c } else { c + nx }];
                }
            }
        }
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                let mut gain = -self.qx[c] - self.qz[c];
                if i > from {
                    gain += self.qx[c - 1];
                }
                if j > 0 {
                    gain += self.qz[c - nx];
                }
                if self.held[c].is_nan() {
                    self.h[c] = (self.h[c] + gain * share).max(0.0);
                } else {
                    self.fell[c] += (gain * share).max(0.0);
                    self.h[c] = ((self.held[c] - self.bed[c]) / self.uy).max(0.0);
                }
            }
        }
    }

    /// Foam and choppiness: made where water breaks, carried by it, dying down.
    pub fn froth(&mut self, deck: &Deck, dt: f32) {
        let (from, to) = self.window;
        let (nx, nz) = (deck.along, deck.wide);
        let (foam_left, stir_left) = ((-dt / FOAM_LASTS).exp(), (-dt / STIR_LASTS).exp());
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                let h = self.h[c];
                if h < FILM {
                    self.next_u[c] = 0.0;
                    self.next_v[c] = 0.0;
                    continue;
                }
                let [u, v] = self.flow(deck, i, j);
                let (x, z) = (
                    (i as f32 - u * dt / DX).clamp(from as f32, (to - 1) as f32),
                    (j as f32 - v * dt / DX).clamp(0.0, (nz - 1) as f32),
                );
                let (i0, j0) = ((x as usize).min(to - 1), (z as usize).min(nz - 1));
                let (i1, j1) = ((i0 + 1).min(to - 1), (j0 + 1).min(nz - 1));
                let (fx, fz) = (x - i0 as f32, z - j0 as f32);
                let corners = [
                    (j0 * nx + i0, (1.0 - fx) * (1.0 - fz)),
                    (j0 * nx + i1, fx * (1.0 - fz)),
                    (j1 * nx + i0, (1.0 - fx) * fz),
                    (j1 * nx + i1, fx * fz),
                ];
                // Never through a wall: a column with none of this water lends none.
                let (mut foam, mut stir, mut weight) = (0.0, 0.0, 0.0);
                for (at, share) in corners {
                    if self.h[at] >= FILM || at == c {
                        foam += self.foam[at] * share;
                        stir += self.stir[at] * share;
                        weight += share;
                    }
                }
                let weight = weight.max(1e-3);
                let (foam, stir) = (foam / weight, stir / weight);

                let fast = u.hypot(v);
                let waves = (G * h.max(0.01)).sqrt();
                let squeezed = -(self.u[c] - if i > from { self.u[c - 1] } else { 0.0 }
                    + self.v[c]
                    - if j > 0 { self.v[c - nx] } else { 0.0 })
                    / DX;
                let breaks =
                    (fast / WHITENS - 1.0).clamp(0.0, 1.5) * (fast / waves - 0.55).clamp(0.0, 1.0);
                let piles = (squeezed - 1.0).clamp(0.0, 4.0) * (fast / WHITENS).min(1.0);
                // What stands beyond a wall leans on nothing here; a dry floor below is leant over.
                let own = self.face(c);
                let wet = |at: usize, sill: f32| {
                    if !self.bed[at].is_finite() || self.face(at).max(own) <= sill {
                        (own, h)
                    } else if self.h[at] >= FILM {
                        (self.face(at), self.h[at])
                    } else {
                        (self.face(at).min(own), 0.0)
                    }
                };
                let beside = [
                    (i + 1 < to).then(|| wet(c + 1, self.east[c])),
                    (i > from).then(|| wet(c - 1, self.east[c - 1])),
                    (j + 1 < nz).then(|| wet(c + nx, self.south[c])),
                    (j > 0).then(|| wet(c - nx, self.south[c - nx])),
                ]
                .map(|side| side.unwrap_or((own, h)));
                // By its steeper side: a front has water behind it and none before.
                let steeper = |of: &dyn Fn((f32, f32)) -> f32| {
                    let [east, west, south, north] = beside.map(of);
                    east.max(west).hypot(south.max(north)) / DX
                };
                // Its face and its depth both: a film down a sloping floor and a pool do not break.
                let lean =
                    steeper(&|side| (side.0 - own).abs()).min(steeper(&|side| (side.1 - h).abs()));
                let steep = ((lean - BREAKS_AT) * 2.5).clamp(0.0, 1.0);
                // A film is too thin to hold froth.
                let body = (h / 0.03).min(1.0);
                // White as it breaks hard, not long; heaped up deep it rolls on and does not spill.
                let spills = (SPILLS_UNDER / h).clamp(SPILLS_DEEP, 1.0);
                let white = ((breaks * 0.55 + (piles * 0.45 + steep * 0.8) * spills) * WHITE_SHARE)
                    .min(WHITE_MOST)
                    * body;
                let left = foam * foam_left;
                self.next_u[c] = left + (white - left).max(0.0) * (dt * WHITENS_AT).min(1.0);
                let chop = (fast - 0.25).clamp(0.0, 2.0) * 0.5 + piles * 0.4 + steep * 0.8;
                // Fast water is choppy at once, not after it has run a while.
                let runs = ((fast - 0.4) * 0.5).clamp(0.0, 0.8);
                self.next_v[c] = (stir * stir_left + chop * dt).max(runs).min(1.0);
            }
        }
        for j in 0..nz {
            for c in j * nx + from..j * nx + to {
                self.foam[c] = self.next_u[c];
                self.stir[c] = self.next_v[c];
            }
        }
    }

    /// At a column's middle, x and z, m/s.
    pub fn flow(&self, deck: &Deck, i: usize, j: usize) -> [f32; 2] {
        let c = j * deck.along + i;
        let west = if i > self.window.0 {
            self.u[c - 1]
        } else {
            self.u[c]
        };
        let north = if j > 0 {
            self.v[c - deck.along]
        } else {
            self.v[c]
        };
        let (mut u, mut v) = (0.5 * (self.u[c] + west), 0.5 * (self.v[c] + north));
        // A column against a wall runs along it as its one open face does.
        if self.u[c] == 0.0 || west == 0.0 {
            u *= 1.5;
        }
        if self.v[c] == 0.0 || north == 0.0 {
            v *= 1.5;
        }
        [u, v]
    }

    /// A plunge at `from` wets the floors and walls its spray reaches, past no wall; `hard` 0 to 1.
    pub fn spray(&mut self, deck: &Deck, from: usize, hard: f32) {
        let hard = hard.clamp(0.0, 1.0);
        let reach = SPRAY_REACH[0] + (SPRAY_REACH[1] - SPRAY_REACH[0]) * hard;
        let high = SPRAY_HIGH[0] + (SPRAY_HIGH[1] - SPRAY_HIGH[0]) * hard;
        let (nx, face) = (deck.along, self.face(from));
        let place = |at: usize| ((at % nx) as f32, (at / nx) as f32);
        let wets = |at: usize| {
            let (here, middle) = (place(at), place(from));
            let far = (here.0 - middle.0).hypot(here.1 - middle.1) * DX;
            (far < reach).then(|| 1.0 - far / reach)
        };
        let mut reached = vec![from];
        let mut next = 0;
        while let Some(&at) = reached.get(next) {
            next += 1;
            let Some(left) = wets(at) else {
                continue;
            };
            let up = face + high * left;
            self.mark[at] = self.mark[at].max(up);
            self.damp[at] = self.damp[at].max(left.sqrt());
            let (i, j) = (at % nx, at / nx);
            let beside = [
                (i + 1 < self.window.1).then(|| (at + 1, self.east[at])),
                (i > self.window.0).then(|| (at - 1, self.east[at - 1])),
                (j + 1 < deck.wide).then(|| (at + nx, self.south[at])),
                (j > 0).then(|| (at - nx, self.south[at - nx])),
            ];
            for (to, sill) in beside.into_iter().flatten() {
                if sill < up && self.bed[to].is_finite() && !reached.contains(&to) {
                    reached.push(to);
                }
            }
        }
    }

    /// What the water touched is wet, and dries from the top down.
    pub fn soak(&mut self, deck: &Deck, dt: f32) {
        let (from, to) = self.window;
        let (nx, nz) = (deck.along, deck.wide);
        for j in 0..deck.wide {
            for i in from..to {
                let c = deck.at(i, j);
                let floor = deck.columns[c].bed;
                if floor.is_nan() {
                    continue;
                }
                self.damp[c] = (self.damp[c] - dt / DRIES).max(0.0);
                // Never under a floor still wet.
                self.mark[c] = if self.damp[c] > 0.0 {
                    (self.mark[c] - MARK_SINKS * dt).max(floor + 0.1)
                } else {
                    f32::NEG_INFINITY
                };
                if self.h[c] >= SEEN {
                    // Choppy water slaps up what it stands against.
                    let lap = 0.02 + 0.1 * self.stir[c];
                    self.mark[c] = self.mark[c].max(floor + self.h[c] + lap);
                    self.damp[c] = 1.0;
                    continue;
                }
                let lapped = |at: usize, sill: f32| {
                    let over = self.bed[at].is_finite() && self.mark[at] > sill;
                    if over {
                        self.damp[at]
                    } else {
                        0.0
                    }
                };
                let beside = [
                    (i + 1 < to).then(|| lapped(c + 1, self.east[c])),
                    (i > from).then(|| lapped(c - 1, self.east[c - 1])),
                    (j + 1 < nz).then(|| lapped(c + nx, self.south[c])),
                    (j > 0).then(|| lapped(c - nx, self.south[c - nx])),
                ];
                let most = beside.into_iter().flatten().fold(0.0, f32::max);
                self.damp[c] = self.damp[c].max(most - LAPS_LESS);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Around {
    west: bool,
    east: bool,
    north: bool,
    south: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flood_plan::Column;

    fn flat(along: usize, wide: usize) -> (Deck, Pool) {
        let count = along * wide;
        let deck = Deck {
            cell: 0,
            low: [0, 0],
            along,
            wide,
            floor: 0.0,
            top: 3.0,
            under_stairs: Vec::new(),
            stairs: Vec::new(),
            strung: Vec::new(),
            columns: vec![
                Column {
                    bed: 0.0,
                    roof: 3.0,
                    hole: false,
                    edges: [0.0; 4],
                };
                count
            ],
            east: vec![f32::NEG_INFINITY; count],
            south: vec![f32::NEG_INFINITY; count],
            ribs: Vec::new(),
        };
        let mut pool = Pool::new(count);
        pool.bed.fill(0.0);
        pool.east.fill(f32::NEG_INFINITY);
        pool.south.fill(f32::NEG_INFINITY);
        pool.window = (0, along);
        pool.awake = true;
        (deck, pool)
    }

    fn held_in(pool: &Pool) -> f32 {
        pool.h.iter().sum()
    }

    #[test]
    fn a_dam_breaks_into_a_front_that_runs_as_ritter_has_it() {
        let (deck, mut pool) = flat(160, 3);
        for j in 0..3 {
            for i in 0..80 {
                pool.h[deck.at(i, j)] = 1.0;
            }
        }
        let whole = held_in(&pool);
        for _ in 0..120 {
            pool.step(&deck, 1.0 / 120.0);
        }
        assert!(
            (held_in(&pool) - whole).abs() < whole * 1e-3,
            "no water lost"
        );
        let at_dam = pool.h[deck.at(80, 1)];
        assert!(
            (at_dam - 4.0 / 9.0).abs() < 0.08,
            "4/9 of it at the dam: {at_dam}"
        );
        let front = (0..160)
            .rfind(|&i| pool.h[deck.at(i, 1)] > 0.01)
            .unwrap_or(0);
        let ran = (front as f32 - 80.0) * DX;
        assert!(
            (3.0..6.3).contains(&ran),
            "2 sqrt(g h), slowed by its drag: {ran}"
        );
    }

    #[test]
    fn still_water_stays_still_over_steps_and_walls() {
        let (deck, mut pool) = flat(20, 20);
        for j in 0..20 {
            for i in 0..20 {
                let at = deck.at(i, j);
                pool.bed[at] = (i / 4) as f32 * 0.2;
                pool.h[at] = (0.7 - pool.bed[at]).max(0.0);
            }
            pool.east[deck.at(9, j)] = f32::INFINITY;
        }
        let was = pool.h.clone();
        for _ in 0..240 {
            pool.step(&deck, 1.0 / 120.0);
        }
        for (now, was) in pool.h.iter().zip(&was) {
            assert!((now - was).abs() < 1e-4, "{now} was {was}");
        }
    }

    #[test]
    fn still_water_is_not_white_for_what_stands_beyond_a_wall() {
        let (deck, mut pool) = flat(20, 6);
        pool.h.fill(0.1);
        for j in 0..6 {
            pool.h[deck.at(10, j)..deck.at(19, j) + 1].fill(1.4);
            pool.east[deck.at(9, j)] = f32::INFINITY;
        }
        for _ in 0..60 {
            pool.froth(&deck, 1.0 / 60.0);
        }
        assert!(pool.foam.iter().all(|&foam| foam == 0.0));
    }

    #[test]
    fn water_goes_round_by_the_door_not_through_the_wall() {
        let (deck, mut pool) = flat(40, 12);
        for j in 0..12 {
            for i in 0..20 {
                pool.h[deck.at(i, j)] = 0.5;
            }
            if j > 3 {
                pool.east[deck.at(19, j)] = f32::INFINITY;
            }
        }
        for _ in 0..12 {
            pool.step(&deck, 1.0 / 120.0);
        }
        assert!(pool.h[deck.at(20, 1)] > 0.01, "in by the door");
        assert_eq!(pool.h[deck.at(20, 10)], 0.0, "not through the wall");
        for _ in 0..2400 {
            pool.step(&deck, 1.0 / 120.0);
        }
        assert!(pool.h[deck.at(30, 10)] > 0.15, "then behind it");
    }

    #[test]
    fn a_wall_wet_dries_from_the_top_down() {
        let (deck, mut pool) = flat(4, 4);
        pool.h.fill(1.0);
        pool.soak(&deck, 0.0);
        let mark = pool.mark[0];
        assert!(mark > 1.0 && pool.damp[0] == 1.0);
        pool.h.fill(0.0);
        for _ in 0..60 {
            pool.soak(&deck, 1.0);
        }
        assert!(pool.mark[0] < mark && pool.mark[0] > 0.5);
        assert!(pool.damp[0] > 0.5 && pool.damp[0] < 1.0);
    }

    #[test]
    fn a_plunges_spray_wets_the_walls_round_it_and_nothing_past_a_wall() {
        let (deck, mut pool) = flat(24, 24);
        pool.h.fill(0.3);
        for j in 0..24 {
            pool.east[deck.at(13, j)] = f32::INFINITY;
        }
        pool.soak(&deck, 0.0);
        let lapped = pool.mark[deck.at(10, 10)];
        pool.spray(&deck, deck.at(10, 10), 1.0);
        let raised = |i: usize, j: usize| pool.mark[deck.at(i, j)] - lapped;
        assert!(
            raised(11, 10) > 0.8 && raised(11, 10) < 1.4,
            "{}",
            raised(11, 10)
        );
        assert!(raised(13, 10) > 0.3 && raised(13, 10) < raised(11, 10));
        assert!(raised(10, 5) > 0.3 && raised(10, 5) < raised(10, 8));
        assert_eq!(raised(14, 10), 0.0, "not through the wall");
        assert_eq!(raised(10, 22), 0.0, "nor further than it is thrown");
        let (soft_deck, mut soft) = flat(24, 24);
        soft.h.fill(0.3);
        soft.soak(&soft_deck, 0.0);
        soft.spray(&soft_deck, soft_deck.at(10, 10), 0.25);
        let softly = soft.mark[soft_deck.at(11, 10)] - lapped;
        assert!(softly > 0.1 && softly < 0.6 * raised(11, 10), "{softly}");
        assert_eq!(soft.mark[soft_deck.at(10, 16)], lapped);
        let dry = |pool: &mut Pool| {
            pool.h.fill(0.0);
            pool.mark.fill(f32::NEG_INFINITY);
            pool.damp.fill(0.0);
        };
        dry(&mut pool);
        pool.h[deck.at(10, 10)] = 0.3;
        pool.spray(&deck, deck.at(10, 10), 1.0);
        assert!(
            pool.damp[deck.at(12, 10)] > 0.3,
            "a dry floor beside it is wet too"
        );
        pool.soak(&deck, 1.0);
        assert!(pool.mark[deck.at(12, 10)] > 0.5, "and stays so a while");
    }

    #[test]
    fn a_floor_is_wet_a_little_way_ahead_of_the_water_and_not_through_a_wall() {
        let (deck, mut pool) = flat(12, 3);
        for j in 0..3 {
            pool.h[deck.at(0, j)] = 0.3;
            pool.h[deck.at(11, j)] = 0.3;
            pool.east[deck.at(10, j)] = f32::INFINITY;
        }
        for _ in 0..8 {
            pool.soak(&deck, 1.0 / 60.0);
        }
        let damp = |i: usize| pool.damp[deck.at(i, 1)];
        assert!(damp(1) > 0.6 && damp(1) < 1.0, "{}", damp(1));
        assert!(damp(2) < damp(1) && damp(3) < damp(2) && damp(3) > 0.0);
        assert_eq!(damp(5), 0.0, "no further");
        assert_eq!(damp(10), 0.0, "nor through a wall");
    }
}
