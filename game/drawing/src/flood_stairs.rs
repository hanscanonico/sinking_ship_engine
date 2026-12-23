//! What runs down a deck's stairs: a film on each tread, over its nosing and down to the next.

use crate::flood_mesh::FloodMesh;
use crate::flood_plan::Deck;
use crate::flood_pool::{Pool, SEEN};
use crate::maths::{lerp, GRAVITY};
use crate::mesh_builder::DrawVertex;
use crate::stair_fittings::{TREAD_THICK, WEB};
use crate::stair_steps::StairSteps;
use glam::Vec3;

/// Metres between the lines down a stair its water is laid on.
const STRAND: f32 = 0.07;
/// Metres of film on a tread, and how far under the wood its dry edge is put.
const FILM: [f32; 2] = [0.007, 0.03];
const DRY: f32 = -0.004;
/// Metres a second: it runs down a stair at least as fast as this.
const RUNS: f32 = 0.9;
/// Metres a nosing stands out of where its tread is laid from.
const NOSE: f32 = 0.024;
/// Lines across a tread, and across the fall off it.
const ROWS: usize = 6;
/// How far down a fall's picture its water comes over the nosing: at 0 it would fade in.
const LIP: f32 = 0.2;

#[derive(Clone, Copy)]
struct Corner {
    at: Vec3,
    speed: f32,
    uv: [f32; 2],
}

/// Where the floor's own water stands at a point of the deck, ship y; `None` where it has none.
pub trait Stands: Fn(f32, f32) -> Option<f32> {}
impl<T: Fn(f32, f32) -> Option<f32>> Stands for T {}

pub fn lay(deck: &Deck, pool: &Pool, eye: Vec3, stands: impl Stands, out: &mut FloodMesh) {
    for stair in &deck.stairs {
        let lines = ((stair.wide - 2.0 * WEB) / STRAND).ceil().max(2.0) as usize;
        let at = (eye - stair.corner).dot(stair.uphill);
        let mut order: Vec<usize> = (0..stair.count).collect();
        // Water writes no depth: the far steps first.
        order.sort_by(|a, b| {
            let off = |index: &usize| (stair.front(*index, stair.wide * 0.5) - at).abs();
            off(b).total_cmp(&off(a))
        });
        for index in order {
            step(deck, pool, stair, (index, lines), &stands, out);
        }
    }
}

/// Metres of water running over a point, 0 where it is dry.
fn runs_at(deck: &Deck, pool: &Pool, at: Vec3) -> f32 {
    let column = deck.column_of(at.x as f64, at.z as f64);
    column.map_or(0.0, |c| {
        let in_window = (pool.window.0..pool.window.1).contains(&(c % deck.along));
        if in_window && pool.h[c] >= SEEN && deck.stair(c) {
            pool.h[c]
        } else {
            0.0
        }
    })
}

/// 0 to 1, smooth from line to line: no two strands of a step run as thick.
fn strand(index: usize, line: usize) -> f32 {
    let at = line as f32 * STRAND;
    let seed = index as f32 * 2.399;
    let wave = (at * 9.0 + seed).sin() + 0.7 * (at * 23.0 + seed * 3.1).sin();
    0.5 + wave / 3.4
}

fn step(
    deck: &Deck,
    pool: &Pool,
    stair: &StairSteps,
    (index, lines): (usize, usize),
    stands: &impl Stands,
    out: &mut FloodMesh,
) {
    let going = stair.going;
    let top = stair.top(index);
    let under = if index == 0 {
        0.0
    } else {
        stair.top(index - 1)
    };
    let inner = stair.wide - 2.0 * WEB;
    let point = |s: f32, line: f32, y: f32| {
        stair.corner
            + stair.uphill * s
            + stair.across * (WEB + inner * line / lines as f32)
            + Vec3::Y * y
    };
    let mut wet = false;
    let mut treads = Vec::with_capacity(lines + 1);
    let mut falls = Vec::with_capacity(lines + 1);
    for line in 0..=lines {
        let nose = stair.front(index, WEB + inner * line as f32 / lines as f32);
        // A bowed or a set-on step may reach past its ramp: its water is the ramp's by it.
        let middle = (nose + going * 0.5).clamp(0.05, stair.run - 0.05);
        let deep = [-1.0, 0.0, 1.0].map(|off: f32| {
            let on = (line as f32 + off).clamp(0.25, lines as f32 - 0.25);
            runs_at(deck, pool, point(middle, on, top))
        });
        let deep = (deep[0] + deep[1] + deep[2]) / 3.0;
        let here = point(middle, line as f32, top);
        let drowned = stands(here.x, here.z).is_some_and(|y| y > here.y);
        let film = if deep <= 0.0 || drowned {
            DRY
        } else {
            wet = true;
            (deep * 0.5).clamp(FILM[0], FILM[1]) * (0.5 + strand(index, line))
        };
        let thick = film.max(0.0);
        let back = nose + going;
        let foot = nose - 0.03 - 1.6 * thick;
        let landing = point(foot, line as f32, under + film);
        let landing = stands(landing.x, landing.z).map_or(under + film, |y| {
            (y - stair.corner.y).clamp(under + film, top)
        });
        let drop = top - landing;
        // How far off the riser the fall stands: behind the tread's front where the step is dry.
        let off = if film > 0.0 { NOSE + film } else { -0.01 };
        // Deep water goes over a nosing already white.
        let deeper = 0.4 * ((thick - FILM[0]) / FILM[1]).clamp(0.0, 1.0);
        let tread = [
            (back - 0.02, top + 2.2 * film, [1.0, 1.0]),
            (back - NOSE - 0.05, top + 1.8 * film, [0.95, 1.0]),
            (back - 0.5 * going, top + 1.2 * film, [0.72, 0.9]),
            (nose + 0.05, top + film, [0.55, 0.7]),
            (nose, top + 0.9 * film, [0.5, 0.7]),
            (nose - 0.5 * off, top + 0.4 * thick, [0.15, 0.7]),
        ];
        let fall = [
            (nose + 0.012, top + 0.95 * film),
            (nose - 0.5 * off, top + 0.45 * thick),
            (nose - 0.9 * off, top - 0.2 * thick),
            (nose - off, top - TREAD_THICK.min(0.35 * drop)),
            (nose - 1.15 * off, top - 0.65 * drop),
            (foot.min(nose - 1.3 * off), landing),
        ];
        treads.push(tread.map(|(s, y, [foam, stir])| Corner {
            at: point(s, line as f32, y),
            speed: RUNS,
            uv: [foam + (1.0 - foam) * deeper, stir],
        }));
        let share = if film > 0.0 { 0.5 } else { 0.0 };
        falls.push(fall.map(|(s, y)| {
            let down = ((top - y) / drop.max(0.02)).clamp(0.0, 1.0);
            Corner {
                at: point(s, line as f32, y),
                speed: (RUNS * RUNS + 2.0 * GRAVITY * (top - y).max(0.0)).sqrt(),
                uv: [share, 2.0 * (index + 1) as f32 + lerp(LIP, 0.97, down)],
            }
        }));
    }
    if !wet {
        return;
    }
    sheet(stair, &treads, &mut out.vertices, &mut out.indices);
    let first = out.falls.0.len();
    sheet(stair, &falls, &mut out.falls.0, &mut out.falls.1);
    for corner in &mut out.falls.0[first..] {
        let [x, y, z] = stair.across.to_array();
        corner.tangent = [x, y, z, corner.tangent[3]];
    }
}

/// Laid from line to line, each running down the stair.
fn sheet(
    stair: &StairSteps,
    laid: &[[Corner; ROWS]],
    vertices: &mut Vec<DrawVertex>,
    indices: &mut Vec<u32>,
) {
    let first = vertices.len() as u32;
    let lines = laid.len() - 1;
    let faces = stair.uphill.cross(stair.across).y.signum();
    for (line, rows) in laid.iter().enumerate() {
        for (row, corner) in rows.iter().enumerate() {
            let (before, after) = (row.max(1) - 1, (row + 1).min(ROWS - 1));
            let down = rows[after].at - rows[before].at;
            let over = laid[(line + 1).min(lines)][row].at - laid[line.max(1) - 1][row].at;
            let normal = (over.cross(down) * faces).normalize_or(Vec3::Y);
            let way = down.normalize_or(-stair.uphill);
            vertices.push(DrawVertex {
                pos: corner.at.into(),
                normal: normal.into(),
                tangent: [way.x, way.y, way.z, corner.speed],
                uv: corner.uv,
                uv1: [0, 0],
            });
        }
    }
    for line in 0..lines as u32 {
        for row in 0..ROWS as u32 - 1 {
            let a = first + line * ROWS as u32 + row;
            let (b, c, d) = (a + 1, a + ROWS as u32, a + ROWS as u32 + 1);
            let quad = if faces > 0.0 {
                [a, c, b, b, c, d]
            } else {
                [a, b, c, b, d, c]
            };
            indices.extend(quad);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flood_plan::Column;
    use sim::rect2::Rect2;
    use sim::ship_ramp::{RampAxis, ShipRamp};
    use sim::vec2::Vec2;

    /// A stair 3 m long and 2 wide, climbing 2 m either way along x, `deep` m running on it.
    fn run(deep: f32, climbs: bool, floor: Option<f32>) -> FloodMesh {
        let (along, wide) = (12, 8);
        let (start, end) = if climbs { (0.0, 2.0) } else { (2.0, 0.0) };
        let ramp = ShipRamp {
            area: Rect2::new(Vec2::new(0.0, 0.0), Vec2::new(3.0, 2.0)),
            axis: RampAxis::X,
            start_height: start,
            end_height: end,
            ..Default::default()
        };
        let column = Column {
            bed: 0.0,
            roof: 5.0,
            hole: false,
            edges: [0.0; 4],
        };
        let deck = Deck {
            cell: 0,
            low: [0, 0],
            along,
            wide,
            floor: 0.0,
            top: 3.0,
            columns: vec![column; along * wide],
            under_stairs: (0..along * wide).map(|at| (at, 0.0)).collect(),
            stairs: StairSteps::of(&ramp).into_iter().collect(),
            strung: Vec::new(),
            east: Vec::new(),
            south: Vec::new(),
            ribs: Vec::new(),
        };
        let mut pool = Pool::new(along * wide);
        pool.h.fill(deep);
        pool.window = (0, along);
        let mut out = FloodMesh::default();
        lay(
            &deck,
            &pool,
            Vec3::new(-3.0, 1.6, 1.0),
            |_, _| floor,
            &mut out,
        );
        out
    }

    #[test]
    fn it_faces_up_and_out_whichever_way_the_stair_climbs() {
        for climbs in [true, false] {
            let mesh = run(0.04, climbs, None);
            assert!(!mesh.indices.is_empty());
            let treads = mesh.indices.as_chunks::<3>().0.iter();
            let treads = treads.map(|t| t.map(|i| mesh.vertices[i as usize]));
            let falls = mesh.falls.1.as_chunks::<3>().0.iter();
            let falls = falls.map(|t| t.map(|i| mesh.falls.0[i as usize]));
            for [a, b, c] in treads.chain(falls) {
                let at = |v: &DrawVertex| Vec3::from(v.pos);
                let wound = (at(&b) - at(&a)).cross(at(&c) - at(&a));
                assert!(wound.dot(Vec3::from(a.normal)) > -1e-5);
                assert!(a.normal[1] > -0.2);
            }
        }
    }

    #[test]
    fn a_dry_stair_has_none_and_a_drowned_step_is_the_floors() {
        assert!(run(0.0, true, None).indices.is_empty());
        let (open, drowned) = (run(0.04, true, None), run(0.04, true, Some(1.0)));
        assert!(drowned.indices.len() < open.indices.len());
        assert!(drowned.vertices.iter().all(|v| v.pos[1] > 0.95));
    }
}
