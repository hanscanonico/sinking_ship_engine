//! Her indoor fittings left undrawn far from the eye (`drawing::far_cull`): binned into cells of
//! CELL metres in her space, which the eye says are drawn each frame; her body and the open air's
//! always drawn. Her rigging's lines are kept apart: one parted with her (`runs`) is gone.

use drawing::far_cull::FarCull;
use glam::{Mat4, Vec3};
use shoal_jobs::JobPool;
use shoal_render::{DrawItem, Renderer, LAYER_INSIDE, LAYER_OPEN_AIR};
use std::collections::BTreeMap;

/// How big a cell of her rooms is, metres: well under FarCull's reach, so a cell goes whole.
pub const CELL: f32 = 12.0;

/// Items placed by one job of a pool: some tens of microseconds' work.
const PLACED_PER_JOB: usize = 4096;

/// A cell's items, each one's middle along her, and the box round them.
type Cell = (Vec<DrawItem>, Vec<f32>, Vec3, Vec3);

/// A bin or cell as drawn: its items, each one's middle along her (x), and how far along her
/// they run, aft to fore. Her pieces are stretches along her: both ends on one, all are.
struct Bin {
    along: (f32, f32),
    xs: Vec<f32>,
    items: Vec<DrawItem>,
}

impl Bin {
    fn of(items: Vec<DrawItem>, xs: Vec<f32>) -> Bin {
        let along = xs.iter().fold((f32::MAX, f32::MIN), |(aft, fore), &x| {
            (aft.min(x), fore.max(x))
        });
        Bin { along, xs, items }
    }
}

/// Her fittings in her own space, binned for culling.
pub struct FarFittings {
    /// Always drawn: what stands in the open air, binned by her length (x) alone.
    kept: Vec<Bin>,
    /// Each cell, held by `cull` in the same order.
    cells: Vec<Bin>,
    cull: FarCull,
    /// Her rigging's lines' pieces (`DrawItem::wire`), always drawn while whole: each with how
    /// far along her (x) its whole line's two ends stand (`runs`).
    lines: Vec<(f32, f32, DrawItem)>,
    /// This frame's bins and cells drawn (by their index among the bins, then the cells), the
    /// matrix each is placed by (or, one cut by her parting, where its items' own start in
    /// `each`), and where each starts among the items placed; kept from frame to frame.
    shown: Vec<(usize, Mat4, Option<usize>)>,
    starts: Vec<usize>,
    each: Vec<Mat4>,
}

impl FarFittings {
    /// Bins `items` (in her space); `sphere` gives a mesh's bounding sphere (centre, radius).
    pub fn new(items: Vec<DrawItem>, sphere: impl Fn(&DrawItem) -> (Vec3, f32)) -> Self {
        let mut open: BTreeMap<i32, (Vec<DrawItem>, Vec<f32>)> = BTreeMap::new();
        let mut binned: BTreeMap<(i32, i32, i32), Cell> = BTreeMap::new();
        for item in items {
            let indoors = item.layers & LAYER_INSIDE != 0 && item.layers & LAYER_OPEN_AIR == 0;
            let (centre, radius) = sphere(&item);
            if !indoors {
                let bin = open.entry((centre.x / CELL).floor() as i32).or_default();
                bin.0.push(item);
                bin.1.push(centre.x);
                continue;
            }
            let at = (centre / CELL).floor();
            let key = (at.x as i32, at.y as i32, at.z as i32);
            let cell = binned.entry(key).or_insert_with(|| {
                let (low, high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                (Vec::new(), Vec::new(), low, high)
            });
            cell.0.push(item);
            cell.1.push(centre.x);
            cell.2 = cell.2.min(centre - Vec3::splat(radius));
            cell.3 = cell.3.max(centre + Vec3::splat(radius));
        }
        let mut cull = FarCull::new();
        let mut cells = Vec::with_capacity(binned.len());
        for (_, (items, xs, low, high)) in binned {
            cull.hold(low, high);
            cells.push(Bin::of(items, xs));
        }
        let kept = open
            .into_values()
            .map(|(items, xs)| Bin::of(items, xs))
            .collect();
        FarFittings {
            kept,
            cells,
            cull,
            lines: Vec::new(),
            shown: Vec::new(),
            starts: Vec::new(),
            each: Vec::new(),
        }
    }

    /// Bins her fittings with the renderer's mesh bounds; her lines, modelled along +X, kept
    /// with their ends.
    pub fn of(r: &Renderer, items: Vec<DrawItem>) -> Self {
        let (lines, items): (Vec<DrawItem>, Vec<DrawItem>) =
            items.into_iter().partition(|item| item.wire);
        let ends = |item: &DrawItem| {
            let s = r.mesh_sphere(item.mesh);
            let end = |x: f32| item.transform.transform_point3(Vec3::new(x, s.y, s.z));
            (end(s.x - s.w), end(s.x + s.w))
        };
        let runs = runs(&lines.iter().map(ends).collect::<Vec<_>>());
        let lines = runs
            .into_iter()
            .zip(lines)
            .map(|((from, to), item)| (from, to, item));
        Self::new(items, |item| {
            let s = r.mesh_sphere(item.mesh);
            let centre = item.transform.transform_point3(s.truncate());
            let scale = item
                .transform
                .x_axis
                .truncate()
                .length()
                .max(item.transform.y_axis.truncate().length())
                .max(item.transform.z_axis.truncate().length());
            (centre, s.w * scale)
        })
        .with_lines(lines.collect())
    }

    /// With her rigging's lines' pieces: each with how far along her its line's ends stand.
    pub fn with_lines(mut self, lines: Vec<(f32, f32, DrawItem)>) -> Self {
        self.lines = lines;
        self
    }

    /// What is drawn from `eye` (world) with her at `ship`, placed in the world into `out`, each
    /// item under `piece(x)`, the matrix of her piece at its `x` (a cell's under one, unless she
    /// parts within it). With a pool, the items are placed on its threads (ADR 0044).
    pub fn drawn(
        &mut self,
        ship: Mat4,
        piece: impl Fn(f32) -> Mat4,
        eye: Vec3,
        out: &mut Vec<DrawItem>,
        pool: Option<&JobPool>,
    ) {
        self.cull.show(ship.inverse().transform_point3(eye), None);
        // Each bin and cell drawn, with the matrix it is placed by, and where it starts among
        // the items placed.
        self.shown.clear();
        self.starts.clear();
        self.each.clear();
        let mut total = 0;
        let cells = self.cells.iter().enumerate();
        let drawn = cells.filter(|(index, _)| !self.cull.is_off(*index));
        for (k, bin) in self.kept.iter().enumerate().chain(drawn) {
            let (aft, fore) = (piece(bin.along.0), piece(bin.along.1));
            // Cut by her parting: each item goes with the piece it stands on.
            let split = (aft != fore).then(|| {
                let from = self.each.len();
                self.each.extend(bin.xs.iter().map(|&x| piece(x)));
                from
            });
            self.shown.push((k, aft, split));
            self.starts.push(total);
            total += bin.items.len();
        }
        let kept = self.kept.len();
        let (shown, starts, each) = (&self.shown, &self.starts, &self.each);
        let (bins, cells) = (&self.kept, &self.cells);
        let items_of = |s: usize| -> &[DrawItem] {
            let (k, _, _) = shown[s];
            if s < kept {
                &bins[k].items
            } else {
                &cells[k].items
            }
        };
        // The items at places `range` of those placed this frame.
        let placed = |range: std::ops::Range<usize>| {
            let first = starts.partition_point(|&start| start <= range.start) - 1;
            let skip = range.start - starts[first];
            (first..shown.len())
                .flat_map(move |s| {
                    let skip = if s == first { skip } else { 0 };
                    let (_, whole, split) = shown[s];
                    let items = items_of(s)[skip..].iter().enumerate();
                    items.map(move |(i, item)| {
                        let at = split.map_or(whole, |from| each[from + skip + i]);
                        DrawItem {
                            transform: at * item.transform,
                            ..*item
                        }
                    })
                })
                .take(range.len())
        };
        match pool {
            Some(pool) if total >= PLACED_PER_JOB * 2 => {
                pool.par_extend(out, total, PLACED_PER_JOB, placed);
            }
            _ if total > 0 => out.extend(placed(0..total)),
            _ => {}
        }
        // A line goes with the piece both its ends stand on; parted with her, it is gone.
        for (from, to, item) in &self.lines {
            let at = piece(*from);
            if at == piece(*to) {
                out.push(DrawItem {
                    transform: at * item.transform,
                    ..*item
                });
            }
        }
    }

    /// Cells held, and how many are undrawn now.
    #[cfg(any(test, feature = "dev"))]
    pub fn counts(&self) -> (usize, usize) {
        (self.cull.count(), self.cull.culled())
    }
}

/// How near a piece of a line begins where the one before it ends, metres, and how nearly the
/// same way it runs (the cosine between them: a hanging line bends little from piece to piece).
const JOINED: f32 = 0.1;
const SAME_WAY: f32 = 0.95;

/// How far along her (x, from and to) the whole line of each piece runs, from the pieces' ends
/// (first, other) in her space: pieces joined end to beginning, running the same way, are one.
pub fn runs(ends: &[(Vec3, Vec3)]) -> Vec<(f32, f32)> {
    let mut line: Vec<usize> = (0..ends.len()).collect();
    let of = |line: &[usize], mut at: usize| {
        while line[at] != at {
            at = line[at];
        }
        at
    };
    for (a, &(a_from, a_to)) in ends.iter().enumerate() {
        for (b, &(b_from, b_to)) in ends.iter().enumerate() {
            let joined = a != b && a_to.distance(b_from) <= JOINED;
            let way = (a_to - a_from)
                .normalize_or_zero()
                .dot((b_to - b_from).normalize_or_zero());
            if joined && way >= SAME_WAY {
                let (a, b) = (of(&line, a), of(&line, b));
                line[a.max(b)] = a.min(b);
            }
        }
    }
    let mut run = vec![(f32::MAX, f32::MIN); ends.len()];
    for (piece, &(from, to)) in ends.iter().enumerate() {
        let whole = &mut run[of(&line, piece)];
        *whole = (whole.0.min(from.x).min(to.x), whole.1.max(from.x).max(to.x));
    }
    (0..ends.len()).map(|piece| run[of(&line, piece)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use shoal_render::{MaterialHandle, MeshHandle};

    fn item(x: f32, layers: u32) -> DrawItem {
        DrawItem::new(
            MeshHandle::placeholder(0),
            MaterialHandle::placeholder(0),
            Mat4::from_translation(Vec3::new(x, 0.0, 0.0)),
        )
        .with_layers(layers)
    }

    fn far(items: Vec<DrawItem>) -> FarFittings {
        FarFittings::new(items, |i| (i.transform.w_axis.truncate(), 0.5))
    }

    #[test]
    fn rooms_far_off_go_and_the_open_air_stays() {
        let mut f = far(vec![
            item(0.0, LAYER_INSIDE),
            item(200.0, LAYER_INSIDE),
            item(200.0, LAYER_OPEN_AIR),
            item(201.0, LAYER_OPEN_AIR | LAYER_INSIDE),
        ]);
        let mut out = Vec::new();
        f.drawn(
            Mat4::IDENTITY,
            |_| Mat4::IDENTITY,
            Vec3::ZERO,
            &mut out,
            None,
        );
        let xs: Vec<f32> = out.iter().map(|i| i.transform.w_axis.x).collect();
        assert_eq!(xs, [200.0, 201.0, 0.0], "the far room's fitting goes");
        let mut parted = Vec::new();
        f.drawn(
            Mat4::IDENTITY,
            |x| Mat4::from_translation(Vec3::Y * if x > 100.0 { 5.0 } else { 0.0 }),
            Vec3::ZERO,
            &mut parted,
            None,
        );
        let ys: Vec<f32> = parted.iter().map(|i| i.transform.w_axis.y).collect();
        assert_eq!(
            ys,
            [5.0, 5.0, 0.0],
            "each cell under the piece it stands on"
        );
        assert_eq!(f.counts(), (2, 1));
    }

    #[test]
    fn a_cell_cut_by_her_parting_has_its_fittings_on_either_piece() {
        // A room's cell (0 to 12 m) and the open air's bin over it, cut at x 7.5: enough items
        // for the pool to place them in jobs, a job's first in the midst of a cell.
        let xs: Vec<f32> = (0..6000).map(|k| k as f32 * 0.002).collect();
        let inside = xs.iter().map(|&x| item(x, LAYER_INSIDE));
        let open = xs.iter().map(|&x| item(x, LAYER_OPEN_AIR));
        let mut f = far(open.chain(inside).collect());
        let piece = |x: f32| Mat4::from_translation(Vec3::Y * if x > 7.5 { 5.0 } else { 0.0 });
        for pool in [None, Some(&JobPool::new(2))] {
            let mut out = Vec::new();
            f.drawn(Mat4::IDENTITY, piece, Vec3::ZERO, &mut out, pool);
            assert_eq!(out.len(), 2 * xs.len());
            for (i, x) in out
                .iter()
                .map(|i| i.transform.w_axis)
                .zip(xs.iter().cycle())
            {
                assert_eq!(
                    (i.x, i.y),
                    (*x, if *x > 7.5 { 5.0 } else { 0.0 }),
                    "on its piece"
                );
            }
        }
    }

    #[test]
    fn a_line_goes_with_its_piece_and_one_parted_with_her_is_gone() {
        let line = |from: f32, to: f32| (from, to, item(from, LAYER_OPEN_AIR).with_wire(true));
        let mut f = far(Vec::new()).with_lines(vec![line(0.0, 40.0), line(60.0, 90.0)]);
        let mut out = Vec::new();
        f.drawn(
            Mat4::IDENTITY,
            |_| Mat4::IDENTITY,
            Vec3::ZERO,
            &mut out,
            None,
        );
        assert_eq!(out.len(), 2, "whole, both drawn");
        // She parts at x 50, her fore piece 5 m up; then at x 30, through the first line.
        for (cut, drawn) in [(50.0, vec![0.0, 5.0]), (30.0, vec![5.0])] {
            out.clear();
            let piece = |x: f32| Mat4::from_translation(Vec3::Y * if x > cut { 5.0 } else { 0.0 });
            f.drawn(Mat4::IDENTITY, piece, Vec3::ZERO, &mut out, None);
            let ys: Vec<f32> = out.iter().map(|i| i.transform.w_axis.y).collect();
            assert_eq!(ys, drawn, "cut at {cut}");
        }
    }

    #[test]
    fn a_lines_pieces_run_as_one_and_lines_that_only_meet_do_not() {
        let at = |x: f32, y: f32| Vec3::new(x, y, 0.0);
        // A stay hanging in three pieces from a masthead, and a shroud down from the same head.
        let stay = [
            (at(0.0, 40.0), at(20.0, 30.0)),
            (at(20.0, 30.0), at(40.0, 21.0)),
            (at(40.0, 21.0), at(60.0, 13.0)),
        ];
        let shroud = (at(0.0, 40.0), at(-3.0, 10.0));
        let back = (at(60.0, 13.0), at(58.0, 30.0));
        let ends = [stay[2], shroud, stay[0], back, stay[1]];
        assert_eq!(
            runs(&ends),
            [
                (0.0, 60.0),
                (-3.0, 0.0),
                (0.0, 60.0),
                (58.0, 60.0),
                (0.0, 60.0)
            ]
        );
    }

    #[test]
    fn the_eye_is_taken_into_her_space() {
        let mut f = far(vec![item(0.0, LAYER_INSIDE), item(200.0, LAYER_INSIDE)]);
        let ship = Mat4::from_translation(Vec3::new(-200.0, 0.0, 0.0));
        let mut out = Vec::new();
        // The eye at the world's origin stands at her x 200.
        f.drawn(ship, |_| ship, Vec3::ZERO, &mut out, None);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].transform.w_axis.x, 0.0, "placed by her: 200 - 200");
    }

    /// A ship's worth of fittings: rooms along 270 m of her on six decks, and what stands in
    /// the open air, `n` items in all.
    fn her_fittings(n: usize) -> FarFittings {
        let mut seed = 5u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 1_000_000) as f32 / 1_000_000.0
        };
        let items = (0..n)
            .map(|k| {
                let at = Vec3::new(
                    rnd() * 270.0 - 135.0,
                    (rnd() * 6.0).floor() * 3.0,
                    rnd() * 28.0 - 14.0,
                );
                let turn = glam::Quat::from_rotation_y(rnd() * 6.0);
                let layers = if k % 5 == 0 {
                    LAYER_OPEN_AIR
                } else {
                    LAYER_INSIDE
                };
                DrawItem::new(
                    MeshHandle::placeholder(k as u32 % 700),
                    MaterialHandle::placeholder(k as u32 % 90),
                    Mat4::from_rotation_translation(turn, at),
                )
                .with_layers(layers)
            })
            .collect();
        far(items)
    }

    /// The pieces she has parted into, by her x.
    fn parted(x: f32) -> Mat4 {
        Mat4::from_rotation_z(x * 1e-3) * Mat4::from_translation(Vec3::Y * x.signum())
    }

    #[test]
    fn placed_on_a_pool_they_are_the_same_items() {
        let mut f = her_fittings(30_000);
        let ship = Mat4::from_rotation_x(0.03);
        let pool = JobPool::new(7);
        let mut serial = vec![item(1.0, LAYER_INSIDE)];
        let mut pooled = serial.clone();
        for eye in [
            Vec3::ZERO,
            Vec3::new(120.0, 3.0, 0.0),
            Vec3::new(500.0, 0.0, 0.0),
        ] {
            serial.truncate(1);
            pooled.truncate(1);
            f.drawn(ship, parted, eye, &mut serial, None);
            f.drawn(ship, parted, eye, &mut pooled, Some(&pool));
            assert!(serial.len() > 6_000, "{} drawn", serial.len());
            assert_eq!(serial.len(), pooled.len());
            for (a, b) in serial.iter().zip(&pooled) {
                assert_eq!(
                    (a.mesh, a.material, a.layers),
                    (b.mesh, b.material, b.layers)
                );
                assert_eq!(
                    a.transform.to_cols_array().map(f32::to_bits),
                    b.transform.to_cols_array().map(f32::to_bits)
                );
            }
        }
    }

    /// Her fittings placed for a frame, on one thread and on a pool: run with `cargo test
    /// --release -p last_one_dry -- --ignored her_fittings_placed_are_timed --nocapture`.
    #[test]
    #[ignore = "a benchmark"]
    fn her_fittings_placed_are_timed() {
        let mut f = her_fittings(44_000);
        let pool = JobPool::new(std::thread::available_parallelism().map_or(4, |n| n.get()));
        let mut out = Vec::new();
        let eye = Vec3::new(20.0, 3.0, 0.0);
        let mut time = |pool: Option<&JobPool>| {
            let mut ms: Vec<f64> = (0..200)
                .map(|k| {
                    out.clear();
                    let ship = Mat4::from_rotation_x(0.01 * k as f32);
                    let t = std::time::Instant::now();
                    f.drawn(ship, parted, eye, &mut out, pool);
                    t.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            ms.sort_by(f64::total_cmp);
            (ms[100], ms[198], out.len())
        };
        let (serial, serial_p99, n) = time(None);
        let (pooled, pooled_p99, _) = time(Some(&pool));
        println!(
            "{n} fittings placed: one thread median {serial:.3} ms (p99 {serial_p99:.3}), on a pool {pooled:.3} ms (p99 {pooled_p99:.3})"
        );
    }
}
