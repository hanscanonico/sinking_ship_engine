//! What her water's ripples run on: each level's current, depth and walls (ADR 0312).

use crate::flood_field::FloodField;
use crate::flood_mesh::runs_on;
use crate::flood_plan::{Deck, Link, GRID};
use crate::flood_pool::{Pool, SEEN};
use crate::maths::smoothstep;
use glam::{Vec2, Vec3};

/// Columns a side given round the eye, and decks at most.
pub const COLUMNS: usize = 96;
pub const DECKS_MOST: usize = 3;
/// Metres a wall's side is thick at least: under a wave's texel, water would run through it.
const WALL_LEAST: f32 = 0.042;
/// Metres the eye stands over its floor.
const EYE_OVER: f32 = 1.6;
/// Metres apart two compartments' floors lie at most to be one level, as the renderer tells them.
const ONE_LEVEL: f32 = 0.3;
/// How a room's water moves (its flow and stir, m/s) from still to unsettled, and the stir of that.
const MOVES: [f32; 2] = [0.1, 1.0];
const CARRIED: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleColumn {
    /// Along her and across, m/s.
    pub flow: [f32; 2],
    pub depth: f32,
    pub stir: f32,
    pub foam: f32,
    /// The share of it walled off on its low x, high x, low z and high z sides.
    pub insets: [f32; 4],
}

/// One level of her, whatever compartments it runs through.
#[derive(Clone, Debug)]
pub struct RippleDeck {
    /// Its place among all her levels, the lowest first: the same from frame to frame.
    pub level: usize,
    /// Its first column on her lattice.
    pub low: [i32; 2],
    pub floor: f32,
    pub top: f32,
    /// x first; none where no water can stand.
    pub columns: Vec<Option<RippleColumn>>,
}

impl RippleDeck {
    pub fn corner(&self) -> Vec2 {
        Vec2::new(self.low[0] as f32, self.low[1] as f32) * GRID as f32
    }
}

type Awake<'a> = (usize, &'a Deck, &'a Pool);

/// The lowest floor of each level, bottom up.
fn levels(decks: &[Deck]) -> Vec<f32> {
    let mut floors: Vec<f32> = decks.iter().map(|deck| deck.floor as f32).collect();
    floors.sort_by(f32::total_cmp);
    floors.dedup_by(|floor, lowest| *floor - *lowest < ONE_LEVEL);
    floors
}

/// The levels under the eye first, `COLUMNS` a side round it.
pub fn read(field: &FloodField, eye: Vec3) -> Vec<RippleDeck> {
    let first = |at: f32| (at / GRID as f32).floor() as i32 - COLUMNS as i32 / 2;
    let low = [first(eye.x), first(eye.z)];
    let near: Vec<Awake> = field
        .awake()
        .filter(|(_, deck, _)| {
            let sides = [deck.along, deck.wide];
            (0..2).all(|k| {
                deck.low[k] < low[k] + COLUMNS as i32 && low[k] < deck.low[k] + sides[k] as i32
            })
        })
        .collect();
    let passing: Vec<&Link> = field.passing().collect();
    let mut levels: Vec<(usize, f32)> = levels(field.decks())
        .into_iter()
        .enumerate()
        .filter(|(_, floor)| near.iter().any(|(_, deck, _)| on_level(deck, *floor)))
        .collect();
    levels.sort_by(|a, b| {
        let off = |floor: f32| (eye.y - EYE_OVER - floor).abs();
        off(a.1).total_cmp(&off(b.1))
    });
    levels.truncate(DECKS_MOST);
    levels
        .into_iter()
        .map(|(level, floor)| of_level(level, floor, &near, &passing, low))
        .collect()
}

fn on_level(deck: &Deck, floor: f32) -> bool {
    (0.0..ONE_LEVEL).contains(&(deck.floor as f32 - floor))
}

fn of_level(
    level: usize,
    floor: f32,
    near: &[Awake],
    passing: &[&Link],
    low: [i32; 2],
) -> RippleDeck {
    let mut out = RippleDeck {
        level,
        low,
        floor,
        top: floor,
        columns: vec![None; COLUMNS * COLUMNS],
    };
    for (_, deck, pool) in near.iter().filter(|(_, deck, _)| on_level(deck, floor)) {
        out.top = out.top.max(deck.top as f32);
        lay(&mut out, deck, pool, f32::NEG_INFINITY);
    }
    // A hall from further down whose water has come up to this level is drawn from here.
    let tall = |deck: &Deck| (deck.floor as f32) < floor && deck.top as f32 > floor + ONE_LEVEL;
    for (_, deck, pool) in near.iter().filter(|(_, deck, _)| tall(deck)) {
        lay(&mut out, deck, pool, floor - ONE_LEVEL);
    }
    for (_, deck, _) in near {
        if on_level(deck, floor) || tall(deck) {
            run_on(&mut out, deck);
        }
    }
    for link in passing {
        join(&mut out, near, link);
    }
    unsettle(&mut out.columns);
    out
}

/// Waves run all through a room from where its water runs or is beaten: none of it lies still.
fn unsettle(columns: &mut [Option<RippleColumn>]) {
    let mut seen = vec![false; columns.len()];
    let mut room = Vec::new();
    for first in 0..columns.len() {
        if seen[first] || columns[first].is_none() {
            continue;
        }
        seen[first] = true;
        room.clear();
        room.push(first);
        let (mut beaten, mut wet, mut next) = (0.0, 0.0, 0);
        while let Some(&at) = room.get(next) {
            next += 1;
            let Some(column) = columns[at] else { continue };
            if column.depth >= SEEN {
                let [u, v] = column.flow;
                let moves = u.hypot(v) + column.stir;
                beaten += moves * moves;
                wet += 1.0;
            }
            let (x, z) = (at % COLUMNS, at / COLUMNS);
            let beside = [
                (x > 0).then(|| at - 1),
                (x + 1 < COLUMNS).then(|| at + 1),
                (z > 0).then(|| at - COLUMNS),
                (z + 1 < COLUMNS).then(|| at + COLUMNS),
            ];
            for (beside, inset) in beside.into_iter().zip(column.insets) {
                let Some(beside) = beside.filter(|_| inset == 0.0) else {
                    continue;
                };
                if !seen[beside] && columns[beside].is_some() {
                    seen[beside] = true;
                    room.push(beside);
                }
            }
        }
        let moves = (beaten / f32::max(wet, 1.0)).sqrt();
        let stir = CARRIED * smoothstep(MOVES[0], MOVES[1], moves);
        for &at in &room {
            if let Some(column) = &mut columns[at] {
                column.stir = column.stir.max(stir);
            }
        }
    }
}

/// The window's columns no other deck has, where this one's water stands over `least`.
fn lay(out: &mut RippleDeck, deck: &Deck, pool: &Pool, least: f32) {
    let span = |k: usize, side: usize| {
        let from = (deck.low[k] - out.low[k]).max(0);
        let to = (deck.low[k] + side as i32 - out.low[k]).min(COLUMNS as i32);
        from..to.max(from)
    };
    let (along, wide) = (span(0, deck.along), span(1, deck.wide));
    for z in wide {
        for x in along.clone() {
            let slot = &mut out.columns[z as usize * COLUMNS + x as usize];
            let i = (x + out.low[0] - deck.low[0]) as usize;
            let j = (z + out.low[1] - deck.low[1]) as usize;
            if slot.is_none() && pool.face(deck.at(i, j)) > least {
                *slot = column(deck, pool, i, j);
            }
        }
    }
}

/// Water runs on into a column a thin wall fills, up to its face; of two sides, the deeper's.
fn run_on(out: &mut RippleDeck, deck: &Deck) {
    let side = COLUMNS as i32;
    let place = |x: i32, z: i32| {
        let inside = (0..side).contains(&x) && (0..side).contains(&z);
        inside.then_some((z * side + x) as usize)
    };
    let mut runs = Vec::new();
    for (i, j) in (0..deck.wide).flat_map(|j| (0..deck.along).map(move |i| (i, j))) {
        let x = deck.low[0] + i as i32 - out.low[0];
        let z = deck.low[1] + j as i32 - out.low[1];
        let Some(from) = place(x, z) else { continue };
        let Some(water) = out.columns[from] else {
            continue;
        };
        let to = [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)];
        for (way, (past, (x, z))) in runs_on(deck, (i, j)).into_iter().zip(to).enumerate() {
            let into = place(x, z).filter(|&at| out.columns[at].is_none());
            if let Some(into) = into.filter(|_| past.abs() >= WALL_LEAST) {
                runs.push((into, way, past.abs(), from, water));
            }
        }
    }
    runs.sort_by(|a, b| a.0.cmp(&b.0).then(b.4.depth.total_cmp(&a.4.depth)));
    runs.dedup_by_key(|run| run.0);
    let goes = |at: Option<usize>, way: usize| {
        let found = at.and_then(|at| runs.binary_search_by_key(&at, |run| run.0).ok());
        found.is_some_and(|run| runs[run].1 == way)
    };
    let shut = WALL_LEAST / GRID as f32;
    for &(into, way, past, from, water) in &runs {
        let (x, z) = ((into % COLUMNS) as i32, (into / COLUMNS) as i32);
        let beside = [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)];
        let mut insets = beside.map(|(x, z)| if goes(place(x, z), way) { 0.0 } else { shut });
        insets[way] = 1.0 - past / GRID as f32;
        insets[way ^ 1] = 0.0;
        out.columns[into] = Some(RippleColumn { insets, ..water });
        if let Some(from) = &mut out.columns[from] {
            from.insets[way] = 0.0;
        }
    }
}

/// Waves and foam run on through an open doorway its water stands over the sill of.
fn join(out: &mut RippleDeck, near: &[Awake], link: &Link) {
    let end = |(index, at): (usize, usize)| {
        let (_, deck, pool) = near.iter().find(|(deck, _, _)| *deck == index)?;
        let x = deck.low[0] + (at % deck.along) as i32 - out.low[0];
        let z = deck.low[1] + (at / deck.along) as i32 - out.low[1];
        let inside = 0..COLUMNS as i32;
        let runs = inside.contains(&x) && inside.contains(&z) && pool.face(at) > link.sill;
        runs.then_some([x, z])
    };
    let (Some(from), Some(to)) = (end(link.from), end(link.to)) else {
        return;
    };
    let sides = match [to[0] - from[0], to[1] - from[1]] {
        [1, 0] => [1, 0],
        [-1, 0] => [0, 1],
        [0, 1] => [3, 2],
        [0, -1] => [2, 3],
        _ => return,
    };
    for ([x, z], side) in [from, to].into_iter().zip(sides) {
        if let Some(column) = &mut out.columns[z as usize * COLUMNS + x as usize] {
            column.insets[side] = 0.0;
        }
    }
}

fn column(deck: &Deck, pool: &Pool, i: usize, j: usize) -> Option<RippleColumn> {
    if j >= deck.wide || i >= deck.along {
        return None;
    }
    let at = deck.at(i, j);
    if !pool.within(deck, at) {
        return None;
    }
    let (from, to) = pool.window;
    let nx = deck.along;
    let parted = |beside: Option<(usize, f32)>| {
        beside.is_none_or(|(beside, sill)| {
            !pool.bed[beside].is_finite() || pool.face(at).max(pool.face(beside)) <= sill
        })
    };
    let beside = [
        (i > from).then(|| (at - 1, pool.east[at - 1])),
        (i + 1 < to).then(|| (at + 1, pool.east[at])),
        (j > 0).then(|| (at - nx, pool.south[at - nx])),
        (j + 1 < deck.wide).then(|| (at + nx, pool.south[at])),
    ];
    let edges = &deck.columns[at].edges;
    let half = GRID as f32 * 0.5;
    let (x, z) = (deck.x(i) as f32, deck.z(j) as f32);
    let short = [
        edges[0] - (x - half),
        x + half - edges[1],
        edges[2] - (z - half),
        z + half - edges[3],
    ];
    let mut insets = [0.0; 4];
    for ((inset, beside), short) in insets.iter_mut().zip(beside).zip(short) {
        if parted(beside) {
            *inset = (short.max(WALL_LEAST) / GRID as f32).min(1.0);
        }
    }
    let deep = pool.h[at];
    Some(RippleColumn {
        flow: if deep >= SEEN {
            pool.flow(deck, i, j)
        } else {
            [0.0; 2]
        },
        depth: deep,
        stir: pool.stir[at],
        foam: pool.foam[at],
        insets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flood_plan::Column;

    /// 8 by 8 columns under half a metre of water, a wall 10 cm thick after the fourth in x.
    fn walled() -> (Deck, Pool) {
        let side = 8;
        let grid = GRID as f32;
        let mut deck = Deck {
            cell: 0,
            low: [0, 0],
            along: side,
            wide: side,
            floor: 0.0,
            top: 3.0,
            columns: Vec::new(),
            under_stairs: Vec::new(),
            stairs: Vec::new(),
            strung: Vec::new(),
            east: vec![f32::NEG_INFINITY; side * side],
            south: vec![f32::NEG_INFINITY; side * side],
            ribs: Vec::new(),
        };
        for at in 0..side * side {
            let (x, z) = ((at % side) as f32 * grid, (at / side) as f32 * grid);
            deck.columns.push(Column {
                bed: 0.0,
                roof: 3.0,
                hole: false,
                edges: [x, x + grid, z, z + grid],
            });
        }
        let mut pool = Pool::new(side * side);
        pool.bed.fill(0.0);
        pool.h.fill(0.5);
        pool.east.fill(f32::NEG_INFINITY);
        pool.south.fill(f32::NEG_INFINITY);
        pool.window = (0, side);
        pool.awake = true;
        for j in 0..side {
            pool.east[deck.at(3, j)] = f32::INFINITY;
            deck.columns[j * side + 3].edges[1] -= 0.05;
            deck.columns[j * side + 4].edges[0] += 0.05;
        }
        (deck, pool)
    }

    #[test]
    fn a_wall_is_given_on_both_its_sides_and_open_water_none() {
        let (deck, pool) = walled();
        let near = |i: usize| column(&deck, &pool, i, 4).expect("water");
        assert_eq!(near(2).insets, [0.0; 4]);
        assert!((near(3).insets[1] - 0.2).abs() < 1e-3 && near(3).insets[0] == 0.0);
        assert!((near(4).insets[0] - 0.2).abs() < 1e-3 && near(4).insets[1] == 0.0);
        assert!(near(0).insets[0] > 0.0, "the deck's own end");
        assert!(column(&deck, &pool, 8, 4).is_none(), "off it");
    }

    #[test]
    fn water_runs_on_to_a_wall_thinner_than_the_column_it_fills_from_its_deeper_side() {
        let (mut deck, mut pool) = walled();
        pool.east.fill(f32::NEG_INFINITY);
        for j in 0..8 {
            let own = deck.at(3, j);
            (deck.columns[own].bed, pool.bed[own]) = (f32::NAN, f32::INFINITY);
            pool.h[own] = 0.0;
            deck.columns[own - 1].edges[1] = 0.75 + 0.11;
            deck.columns[own + 1].edges[0] = 1.0 - 0.09;
            pool.h[own + 1] = 0.3;
        }
        let given = of_level(0, 0.0, &[(0, &deck, &pool)], &[], [0, 0]);
        let at = |x: usize| given.columns[4 * COLUMNS + x].expect("water");
        assert_eq!((at(3).depth, at(2).insets[1]), (0.5, 0.0));
        let apart = Vec2::from_slice(&at(3).insets) - Vec2::new(0.0, 0.56);
        assert!(apart.length() < 1e-3, "{:?}", at(3).insets);
        assert_eq!(at(3).insets[2..], [0.0; 2], "on along the wall");
        assert!(at(4).insets[0] > 0.0, "the shallower side");
    }

    #[test]
    fn a_low_sill_parts_no_water_that_stands_over_it() {
        let (deck, mut pool) = walled();
        pool.east.fill(0.2);
        let over = column(&deck, &pool, 3, 4).expect("water");
        assert_eq!(over.insets[1], 0.0);
        pool.h.fill(0.1);
        let under = column(&deck, &pool, 3, 4).expect("water");
        assert!(under.insets[1] > 0.0);
    }

    #[test]
    fn a_level_is_given_round_the_eye_wherever_its_decks_end() {
        let (deck, pool) = walled();
        let given = of_level(5, 0.0, &[(0, &deck, &pool)], &[], [-44, -44]);
        assert_eq!(given.columns.len(), COLUMNS * COLUMNS);
        assert_eq!(given.columns.iter().flatten().count(), 64);
        let first = given.columns.iter().position(Option::is_some).expect("one");
        assert_eq!([first % COLUMNS, first / COLUMNS], [44, 44]);
    }

    #[test]
    fn compartments_side_by_side_are_one_level_and_an_open_door_joins_them() {
        let ((fore, water), (mut aft, _)) = (walled(), walled());
        aft.low = [8, 0];
        aft.floor = 0.1;
        assert_eq!(levels(&[fore.clone(), aft.clone()]), [0.0]);
        let near = [(0, &fore, &water), (1, &aft, &water)];
        let link = Link {
            opening: 0,
            from: (0, fore.at(7, 2)),
            to: (1, aft.at(0, 2)),
            axis: 0,
            sill: 0.2,
            head: 2.0,
        };
        let given = of_level(0, 0.0, &near, &[&link], [0, 0]);
        let at = |x: usize, z: usize| given.columns[z * COLUMNS + x].expect("water").insets;
        assert_eq!((at(7, 2)[1], at(8, 2)[0]), (0.0, 0.0), "the doorway");
        assert!(at(7, 3)[1] > 0.0 && at(8, 3)[0] > 0.0, "the wall by it");
    }

    #[test]
    fn a_room_is_unsettled_all_through_by_what_runs_in_it_and_the_next_one_is_not() {
        let (deck, mut pool) = walled();
        for j in 0..8 {
            pool.stir[deck.at(1, j)] = 1.0;
        }
        let given = of_level(0, 0.0, &[(0, &deck, &pool)], &[], [0, 0]);
        let stir = |x: usize| given.columns[4 * COLUMNS + x].expect("water").stir;
        assert!(stir(3) > 0.1 && stir(3) < 1.0, "{}", stir(3));
        assert_eq!((stir(1), stir(4)), (1.0, 0.0), "beaten, and past the wall");
    }

    #[test]
    fn a_halls_water_is_given_on_the_level_it_has_come_up_to() {
        let over = |h: f32| {
            let (hall, mut water) = walled();
            let deep = Deck {
                floor: -4.0,
                ..hall
            };
            water.bed.fill(-4.0);
            water.uy = 1.0;
            water.h.fill(h);
            let given = of_level(1, 0.0, &[(0, &deep, &water)], &[], [0, 0]);
            given.columns.iter().flatten().count()
        };
        assert_eq!((over(2.0), over(4.5)), (0, 64));
    }
}
