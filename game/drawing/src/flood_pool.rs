//! One deck's shallow water, stepped with its momentum kept (Stelling & Duinmeijer 2003, ADR 0159).

use crate::flood_plan::{Deck, GRID};
use crate::maths::{smoothstep, GRAVITY_F64};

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
const FOAM_LASTS: f32 = 3.0;
const STIR_LASTS: f32 = 6.0;
/// m/s over which running water breaks white, where it runs faster than its waves.
const WHITENS: f32 = 1.6;
/// How steep a face stands before it breaks, metres a metre.
const BREAKS_AT: f32 = 0.28;
/// Metres a second water loses running down its own slope, from smooth to a white chute.
const FALLS: [f32; 2] = [0.12, 0.55];
const FALLS_DEEP: [f32; 2] = [0.2, 0.5];
/// Per second, towards how white it is to be.
const WHITENS_AT: f32 = 4.0;
const WHITE_MOST: f32 = 0.85;
/// Of what breaks, how much shows white: more, and one swimmer lays a carpet down a corridor.
const WHITE_SHARE: f32 = 0.6;
/// Water faster than its own waves breaks up white: by how many times, m/s, stir, and how white.
const RACES: [f32; 2] = [1.1, 1.7];
const RACES_FAST: [f32; 2] = [0.5, 1.0];
const RACES_BEATEN: [f32; 2] = [0.4, 0.8];
const RACES_WHITE: f32 = 0.8;
/// Of a column's water, the share come within a frame from which it is a front's.
const FILLED: f32 = 0.15;
const SPILLS_UNDER: f32 = 0.4;
const SPILLS_DEEP: f32 = 0.6;
/// How fast a current turns on itself, per second, from smooth to torn white; the depth it takes.
const TEARS: [f32; 2] = [0.6, 2.2];
const TEARS_DEEP: [f32; 2] = [0.05, 0.2];
/// m/s of water along a wall, from smooth to white.
const RUBS: [f32; 2] = [0.7, 1.9];
const TORN_WHITE: f32 = 0.85;
/// Per second: water is past what tears it in a fifth of one.
const TEARS_AT: f32 = 14.0;
/// How white a tumbling front leaves each column on behind it, and how fast, per second.
const TRAILS: [f32; 6] = [0.85, 0.75, 0.62, 0.48, 0.34, 0.2];
const TRAILS_AT: f32 = 14.0;
/// m/s the mark water leaves on a wall sinks at; seconds a floor takes to dry.
const MARK_SINKS: f32 = 0.006;
/// Metres more up a wall that beaten water slaps: its crests stand 15 cm over its level alone.
const SLAPS: f32 = 0.3;
/// m/s it runs at from where it slaps so to where it does whole.
const SLAPS_FROM: [f32; 2] = [0.4, 1.2];
const DRIES: f32 = 150.0;
/// Of a floor's wetness, what each column further from the water loses: it laps ahead of its edge.
const LAPS_LESS: f32 = 0.3;
/// Soaks a wet edge takes to lap as far as it goes from water just shown.
const LAPS: usize = 6;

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
    /// `froth`'s own: each column's `flow`, its foam carried once, the least and most of its source.
    ways: Vec<[f32; 2]>,
    carried: Vec<f32>,
    between: Vec<[f32; 2]>,
    /// Columns along her worked out: from, to.
    pub window: (usize, usize),
    pub awake: bool,
    /// The world's up along hers.
    pub uy: f32,
}

impl Pool {
    /// `of` the column east, west, south and north of it in the window, and the sill between.
    fn beside<T>(
        &self,
        deck: &Deck,
        (i, j): (usize, usize),
        of: impl Fn(usize, f32) -> T,
    ) -> [Option<T>; 4] {
        let (c, nx) = (deck.at(i, j), deck.along);
        let (from, to) = self.window;
        [
            (i + 1 < to).then(|| of(c + 1, self.east[c])),
            (i > from).then(|| of(c - 1, self.east[c - 1])),
            (j + 1 < deck.wide).then(|| of(c + nx, self.south[c])),
            (j > 0).then(|| of(c - nx, self.south[c - nx])),
        ]
    }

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
            ways: vec![[0.0; 2]; count],
            carried: zeros(),
            between: vec![[0.0; 2]; count],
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

    /// What runs over each column's east and south faces at the speeds there now.
    fn run_over(&mut self, deck: &Deck) {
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
    }

    pub fn step(&mut self, deck: &Deck, dt: f32) {
        self.run_over(deck);
        let (from, to) = self.window;
        let (nx, nz) = (deck.along, deck.wide);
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
        // A film beside deep water carries little of its rush: all of it holds that up as a wall.
        let (least, most) = (self.h[c].min(self.h[e]), self.h[c].max(self.h[e]));
        let even = (2.0 * least / most.max(FILM)).min(1.0);
        if left {
            let in_ = 0.5 * (crossing[c - aside] + crossing[e - aside]);
            if in_ > 0.0 {
                turn -= even * in_ * (speeds[c - aside] - old);
            }
        }
        if right {
            let in_ = 0.5 * (crossing[c] + crossing[e]);
            if in_ < 0.0 {
                turn += even * in_ * (speeds[c + aside] - old);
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
        self.run_over(deck);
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
                if self.h[c] < FILM {
                    self.carried[c] = 0.0;
                    continue;
                }
                let [u, v] = self.flow(deck, i, j);
                let (mut foam, mut stir, mut weight) = (0.0, 0.0, 0.0);
                let (mut least, mut most) = (f32::MAX, 0.0f32);
                for (at, share) in self.corners(deck, i, j, [-u * dt, -v * dt]) {
                    // Never through a wall: a column with none of this water lends none.
                    if share > 0.0 && (self.h[at] >= FILM || at == c) {
                        foam += self.foam[at] * share;
                        stir += self.stir[at] * share;
                        weight += share;
                        least = least.min(self.foam[at]);
                        most = most.max(self.foam[at]);
                    }
                }
                let weight = weight.max(1e-3);
                self.ways[c] = [u, v];
                self.carried[c] = foam / weight;
                self.between[c] = [least.min(most), most];
                self.next_v[c] = stir / weight;

                // A front outruns the water in it: what fills a column brings its own white along.
                let beside = [
                    (i > from).then(|| (c - 1, self.u[c - 1])),
                    (i + 1 < to).then(|| (c + 1, -self.u[c])),
                    (j > 0).then(|| (c - nx, self.v[c - nx])),
                    (j + 1 < nz).then(|| (c + nx, -self.v[c])),
                ];
                let (mut came, mut white, mut beaten) = (0.0, 0.0, 0.0);
                for (at, speed) in beside.into_iter().flatten() {
                    let depth = speed.max(0.0) * self.h[at] * dt / DX;
                    came += depth;
                    white += self.foam[at] * depth;
                    beaten += self.stir[at] * depth;
                }
                let filled = (came / self.h[c]).min(1.0);
                if filled > FILLED {
                    let foam = self.foam[c] + (white / came - self.foam[c]) * filled;
                    self.carried[c] = foam;
                    self.between[c] = [foam, foam];
                    self.next_v[c] = self.stir[c] + (beaten / came - self.stir[c]) * filled;
                }
            }
        }
        for j in 0..nz {
            for i in from..to {
                let c = j * nx + i;
                let h = self.h[c];
                if h < FILM {
                    self.next_u[c] = 0.0;
                    self.next_v[c] = 0.0;
                    continue;
                }
                let [u, v] = self.ways[c];
                let stir = self.next_v[c];
                let [least, most] = self.between[c];
                // Carried on and back again, its error taken off: else a streak smears to a haze.
                let foam = if most > least {
                    let back = self.back(c, self.corners(deck, i, j, [u * dt, v * dt]));
                    (self.carried[c] + 0.5 * (self.foam[c] - back)).clamp(least, most)
                } else {
                    most
                };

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
                let beside = self
                    .beside(deck, (i, j), wet)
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
                let [east, west, south, north] = beside.map(|side| side.0);
                let falls = -(u * (east - west) + v * (south - north)) / (2.0 * DX);
                // A thin front running out over a floor is no chute: white there is a line drawn on it.
                let falls = smoothstep(FALLS[0], FALLS[1], falls)
                    * smoothstep(FALLS_DEEP[0], FALLS_DEEP[1], h);
                // A film is too thin to hold froth.
                let body = (h / 0.03).min(1.0);
                // White as it breaks hard, not long; heaped up deep it rolls on and does not spill.
                let spills = (SPILLS_UNDER / h).clamp(SPILLS_DEEP, 1.0);
                let torn = self.torn(deck, i, j)
                    * smoothstep(TEARS_DEEP[0], TEARS_DEEP[1], h)
                    * TORN_WHITE;
                let races = smoothstep(RACES[0], RACES[1], fast / waves)
                    * smoothstep(RACES_FAST[0], RACES_FAST[1], fast)
                    * smoothstep(RACES_BEATEN[0], RACES_BEATEN[1], stir);
                let white = ((breaks * 0.55 + (piles * 0.45 + steep * 0.8) * spills) * WHITE_SHARE)
                    .max(falls * WHITE_MOST)
                    .max(races * RACES_WHITE)
                    .min(WHITE_MOST)
                    * body;
                let left = foam * foam_left;
                let grown = left + (white - left).max(0.0) * (dt * WHITENS_AT).min(1.0);
                let tears = left + (torn * body - left).max(0.0) * (dt * TEARS_AT).min(1.0);
                self.next_u[c] = grown.max(tears);
                let chop =
                    (fast - 0.25).clamp(0.0, 2.0) * 0.5 + piles * 0.4 + steep * 0.8 + falls * 2.0;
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
        self.trail(deck, dt);
    }

    /// A tumbling front sheds foam into the water behind it, thinner the longer ago it passed.
    fn trail(&mut self, deck: &Deck, dt: f32) {
        let (from, to) = self.window;
        let mut shed = Vec::new();
        for j in 0..deck.wide {
            for i in from..to {
                if self.h[deck.at(i, j)] < SEEN {
                    continue;
                }
                let Some(tumbles) = front(deck, self, i, j) else {
                    continue;
                };
                let (di, dj) = way(self.flow(deck, i, j)).1;
                let sills = if dj == 0 { &self.east } else { &self.south };
                let mut last = deck.at(i, j);
                for (k, white) in (1..).zip(TRAILS) {
                    let (i, j) = (
                        i.wrapping_add_signed(-k * di),
                        j.wrapping_add_signed(-k * dj),
                    );
                    if !(from..to).contains(&i) || j >= deck.wide {
                        break;
                    }
                    let c = deck.at(i, j);
                    if self.h[c] < SEEN || sills[c.min(last)] >= self.face(c) {
                        break;
                    }
                    last = c;
                    shed.push((c, white * tumbles));
                }
            }
        }
        for (c, white) in shed {
            self.foam[c] += (white - self.foam[c]).max(0.0) * (dt * TRAILS_AT).min(1.0);
        }
    }

    /// The four columns round a place `off` metres from a column's middle, and each one's share.
    fn corners(&self, deck: &Deck, i: usize, j: usize, off: [f32; 2]) -> [(usize, f32); 4] {
        let (from, to) = self.window;
        let (nx, nz) = (deck.along, deck.wide);
        let x = (i as f32 + off[0] / DX).clamp(from as f32, (to - 1) as f32);
        let z = (j as f32 + off[1] / DX).clamp(0.0, (nz - 1) as f32);
        let (i0, j0) = ((x as usize).min(to - 1), (z as usize).min(nz - 1));
        let (i1, j1) = ((i0 + 1).min(to - 1), (j0 + 1).min(nz - 1));
        let (fx, fz) = (x - i0 as f32, z - j0 as f32);
        [
            (j0 * nx + i0, (1.0 - fx) * (1.0 - fz)),
            (j0 * nx + i1, fx * (1.0 - fz)),
            (j1 * nx + i0, (1.0 - fx) * fz),
            (j1 * nx + i1, fx * fz),
        ]
    }

    /// The foam `carried` to a column, carried back to it from the columns it went on to.
    fn back(&self, c: usize, ahead: [(usize, f32); 4]) -> f32 {
        let (mut foam, mut weight) = (0.0, 0.0);
        for (at, share) in ahead {
            if self.h[at] >= FILM || at == c {
                foam += self.carried[at] * share;
                weight += share;
            }
        }
        foam / weight.max(1e-3)
    }

    /// How white a current tears itself, 0 to 1: past slacker water, and along a wall.
    fn torn(&self, deck: &Deck, i: usize, j: usize) -> f32 {
        let (from, to) = self.window;
        let (nx, nz) = (deck.along, deck.wide);
        let c = j * nx + i;
        if self.h[c] <= TEARS_DEEP[0] {
            return 0.0;
        }
        let own = self.face(c);
        let [u, v] = self.ways[c];
        let open = |at: usize, sill: f32| {
            let wet = self.h[at] >= FILM && self.bed[at].is_finite();
            (wet && self.face(at).max(own) > sill).then(|| self.ways[at])
        };
        let when = |there: bool, way: &dyn Fn() -> Option<[f32; 2]>| there.then(way).flatten();
        let east = when(i + 1 < to, &|| open(c + 1, self.east[c]));
        let west = when(i > from, &|| open(c - 1, self.east[c - 1]));
        let south = when(j + 1 < nz, &|| open(c + nx, self.south[c]));
        let north = when(j > 0, &|| open(c - nx, self.south[c - nx]));
        // Beside a wall the difference over it is the wall's to make, not a turn of the water's.
        let across = |a: Option<[f32; 2]>, b: Option<[f32; 2]>, axis: usize, own: f32| {
            let (a, b) = (
                a.map_or(own, |way| way[axis]),
                b.map_or(own, |way| way[axis]),
            );
            (a - b) / (2.0 * DX)
        };
        let turns = (across(east, west, 1, v) - across(south, north, 0, u)).abs();
        let walled = |a: Option<[f32; 2]>, b: Option<[f32; 2]>| a.is_none() || b.is_none();
        let along = |walled: bool, speed: f32| if walled { speed.abs() } else { 0.0 };
        let rubs = along(walled(east, west), v).max(along(walled(south, north), u));
        smoothstep(TEARS[0], TEARS[1], turns).max(smoothstep(RUBS[0], RUBS[1], rubs))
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

    /// A wet edge whole at once, as frames standing still would leave it: for water first shown.
    pub fn steep(&mut self, deck: &Deck) {
        for _ in 0..LAPS {
            self.soak(deck, 0.0);
        }
    }

    /// What the water touched is wet, and dries from the top down.
    pub fn soak(&mut self, deck: &Deck, dt: f32) {
        let (from, to) = self.window;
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
                    let stir = self.stir[c].clamp(0.0, 1.0);
                    let [u, v] = self.flow(deck, i, j);
                    let runs = smoothstep(SLAPS_FROM[0], SLAPS_FROM[1], u.hypot(v));
                    let lap = 0.02 + 0.1 * stir + SLAPS * stir * stir * runs;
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
                let beside = self.beside(deck, (i, j), lapped);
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

/// A flood's front over a dry floor tumbles: from what m/s, and before how deep a bank (m).
const FRONT_RUNS: [f32; 2] = [0.5, 1.2];
const FRONT_BANKS: [f32; 2] = [0.02, 0.06];

/// Of its bank, how deep it runs over: whole, and none; of its speed, from what that is its own.
const FRONT_OVER: [f32; 2] = [0.25, 0.65];
const FRONT_OWN: f32 = 0.3;

/// The speed a flow mostly runs at along her lattice (m/s), and its step from column to column.
pub(crate) fn way([u, v]: [f32; 2]) -> (f32, (isize, isize)) {
    if u.abs() > v.abs() {
        (u, (u.signum() as isize, 0))
    } else {
        (v, (0, v.signum() as isize))
    }
}

/// How hard a column tumbles as a flood's front: dry floor before it, a bank of water behind.
pub(crate) fn front(deck: &Deck, pool: &Pool, i: usize, j: usize) -> Option<f32> {
    let [u, v] = pool.flow(deck, i, j);
    if u.abs().max(v.abs()) < FRONT_RUNS[0] {
        return None;
    }
    let (along, step) = way([u, v]);
    let there = |k: isize| {
        let (i, j) = (
            i.checked_add_signed(k * step.0)?,
            j.checked_add_signed(k * step.1)?,
        );
        let c = (i < deck.along && j < deck.wide).then(|| deck.at(i, j))?;
        pool.bed[c].is_finite().then_some(c)
    };
    // A dry room beyond a wall is no floor before it.
    let level = pool.bed[deck.at(i, j)] + pool.h[deck.at(i, j)];
    let runs_to = |from: usize, to: usize| {
        let sills = if step.0 == 0 { &pool.south } else { &pool.east };
        sills[from.min(to)] < level
    };
    let next = there(1).filter(|&c| runs_to(deck.at(i, j), c))?;
    let after = there(2).filter(|&c| runs_to(next, c));
    let bank = pool.h[there(-1)?];
    // Two that meet would both end in a frame: a thin water not running with it is as good as dry.
    let lies = |c: usize| {
        let [u, v] = pool.flow(deck, c % deck.along, c / deck.along);
        let on = u * step.0 as f32 + v * step.1 as f32;
        if pool.h[c] < SEEN {
            0.0
        } else if on < FRONT_OWN * along.abs() {
            pool.h[c] / bank.max(SEEN)
        } else {
            f32::INFINITY
        }
    };
    let over = after.map_or(f32::INFINITY, lies).min(lies(next));
    let hard = smoothstep(FRONT_RUNS[0], FRONT_RUNS[1], along.abs())
        * smoothstep(FRONT_BANKS[0], FRONT_BANKS[1], bank)
        * (1.0 - smoothstep(FRONT_OVER[0], FRONT_OVER[1], over));
    (hard > 0.02).then_some(hard)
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
    fn water_running_down_its_own_slope_is_white_and_no_water_running_level_is() {
        let whitened = |slope: f32, speed: f32| {
            let (deck, mut pool) = flat(20, 6);
            for j in 0..6 {
                for i in 0..20 {
                    pool.h[deck.at(i, j)] = 1.5 - i as f32 * DX * slope;
                }
            }
            pool.u.fill(speed);
            for _ in 0..60 {
                pool.froth(&deck, 1.0 / 60.0);
            }
            pool.foam[deck.at(10, 3)]
        };
        assert_eq!(whitened(0.0, 1.5), 0.0);
        assert!(whitened(0.2, 1.5) > 0.2, "{}", whitened(0.2, 1.5));
        assert_eq!(whitened(0.2, -1.5), 0.0, "a wave run up is not beaten");
    }

    #[test]
    fn a_current_tears_white_past_slack_water_and_along_a_wall_and_not_between() {
        let (deck, mut pool) = flat(20, 12);
        pool.h.fill(1.0);
        for i in 0..20 {
            for j in 0..6 {
                pool.u[deck.at(i, j)] = 1.7;
            }
        }
        for _ in 0..60 {
            pool.froth(&deck, 1.0 / 60.0);
        }
        let foam = |j: usize| pool.foam[deck.at(10, j)];
        assert!(foam(0) > 0.4, "along the wall: {}", foam(0));
        assert!(foam(5) > 0.4, "past slack water: {}", foam(5));
        assert!(foam(3) < 0.02, "within the current: {}", foam(3));
        assert!(foam(10) < 0.02, "in slack water: {}", foam(10));
    }

    #[test]
    fn foam_is_carried_without_smearing() {
        let (deck, mut pool) = flat(60, 9);
        pool.h.fill(1.0);
        pool.u.fill(1.0);
        for (i, j) in (9..12).flat_map(|i| (3..6).map(move |j| (i, j))) {
            pool.foam[deck.at(i, j)] = 1.0;
        }
        for _ in 0..90 {
            pool.froth(&deck, 1.0 / 60.0);
        }
        let row = |i: usize| pool.foam[deck.at(i, 4)];
        let most = (0..60).map(row).fold(0.0, f32::max);
        let held = most / (-1.5 / FOAM_LASTS).exp();
        assert!(held > 0.75, "of what time leaves: {held}");
        let middle =
            (0..60).map(|i| i as f32 * row(i)).sum::<f32>() / (0..60).map(row).sum::<f32>();
        // Held between its neighbours, a hard front lags: a column in six, no more.
        assert!((middle - 16.0).abs() < 1.0, "1.5 m on, column 16: {middle}");
    }

    #[test]
    fn a_front_brings_the_white_of_the_water_that_fills_it() {
        let (deck, mut pool) = flat(80, 3);
        for (i, j) in (0..40).flat_map(|i| (0..3).map(move |j| (i, j))) {
            let c = deck.at(i, j);
            pool.h[c] = 0.12;
            pool.foam[c] = 0.8;
            pool.stir[c] = 0.8;
        }
        for frame in 0..40 {
            for _ in 0..2 {
                pool.step(&deck, 1.0 / 120.0);
            }
            pool.froth(&deck, 1.0 / 60.0);
            let front = (0..80)
                .rfind(|&i| pool.h[deck.at(i, 1)] > SEEN)
                .unwrap_or(0);
            let c = deck.at(front, 1);
            assert!(pool.foam[c] > 0.35, "frame {frame}: foam {}", pool.foam[c]);
            assert!(pool.stir[c] > 0.35, "frame {frame}: stir {}", pool.stir[c]);
        }
    }

    #[test]
    fn a_fast_front_trails_foam_thinner_the_further_behind_and_not_past_a_wall() {
        let trailed = |speed: f32, wall: Option<usize>| -> Vec<f32> {
            let (deck, mut pool) = flat(30, 3);
            for j in 0..3 {
                pool.h[deck.at(0, j)..deck.at(20, j)].fill(0.2);
                pool.u[deck.at(0, j)..deck.at(20, j)].fill(speed);
                if let Some(at) = wall {
                    pool.east[deck.at(at, j)] = f32::INFINITY;
                }
            }
            for _ in 0..30 {
                pool.trail(&deck, 1.0 / 60.0);
            }
            (0..30).map(|i| pool.foam[deck.at(i, 1)]).collect()
        };
        let foam = trailed(1.5, None);
        assert!(foam[18] > 0.7, "just behind it: {}", foam[18]);
        // The last two wet columns are both its front.
        let from = 18 - TRAILS.len();
        let behind = &foam[from..18];
        assert!(behind.is_sorted_by(|a, b| a < b), "{behind:?}");
        assert!(foam[..from].iter().all(|&foam| foam == 0.0), "{foam:?}");
        assert!(foam[20..].iter().all(|&foam| foam == 0.0), "none on dry");
        assert!(trailed(0.4, None).iter().all(|&foam| foam == 0.0), "slow");
        let walled = trailed(1.5, Some(16));
        assert!(walled[17] > 0.0 && walled[16] == 0.0, "{walled:?}");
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
    fn a_current_past_a_door_leaves_no_dry_floor_beside_its_post() {
        let (deck, mut pool) = flat(40, 16);
        for i in (0..16).chain(20..40) {
            pool.south[deck.at(i, 7)] = f32::INFINITY;
        }
        for _ in 0..180 {
            for (i, j) in (0..40).flat_map(|i| (0..8).map(move |j| (i, j))) {
                pool.h[deck.at(i, j)] = 0.5;
                pool.u[deck.at(i, j)] = 2.0;
            }
            pool.step(&deck, 1.0 / 120.0);
        }
        let past = pool.h[deck.at(17, 9)];
        let beside = pool.h[deck.at(15, 9)];
        assert!(past > 0.05, "in by the door: {past}");
        assert!(
            beside > 0.02,
            "behind the post it comes from: {beside} by {past}"
        );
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

    #[test]
    fn water_first_shown_is_wet_as_far_as_frames_would_leave_it() {
        let (deck, mut pool) = flat(12, 12);
        for at in [deck.at(5, 5), deck.at(6, 5), deck.at(6, 6)] {
            pool.h[at] = 0.3;
        }
        pool.steep(&deck);
        let once = pool.damp.clone();
        for _ in 0..8 {
            pool.soak(&deck, 0.0);
        }
        assert_eq!(once, pool.damp);
        assert!(pool.damp[deck.at(2, 5)] > 0.0 && pool.damp[deck.at(9, 6)] > 0.0);
    }
}
