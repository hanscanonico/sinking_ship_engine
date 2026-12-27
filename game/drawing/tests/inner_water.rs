//! The water inside her (C4): Unity's CellSloshTests and InnerWaterTests, less the alpha one.

use crate::common;
use crate::sinking_common;

use drawing::cell_slosh::{self, CellSlosh};
use drawing::front_mask;
use drawing::hull_shape::HullShape;
use drawing::inner_water::{self, Fronts, InnerWater};
use sim::sinking::cell_map::CellMap;
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use sim::vec4::Vec4;
use sinking_common::sim;
use std::sync::Arc;

const FRAME: f64 = 1.0 / 60.0;
const TURN: f64 = 0.06;

/// φ, the water's tilt from level, each frame from level at rest.
fn tilts(angle: impl Fn(f64) -> f64, seconds: f64, omega: f64) -> Vec<f64> {
    let mut tilts = Vec::new();
    let mut against = -angle(0.0);
    let mut turning = 0.0;
    let mut was = angle(0.0);
    let mut time = FRAME;
    while time <= seconds {
        let now = angle(time);
        (against, turning) = cell_slosh::swung(against, turning, was, now, FRAME, omega);
        was = now;
        tilts.push(against + now);
        time += FRAME;
    }

    tilts
}

#[test]
fn its_period_is_the_tanks_first_mode() {
    let length = 6.0;
    let deep = (std::f64::consts::PI * drawing::maths::GRAVITY_F64 / length).sqrt();
    assert!(
        (cell_slosh::omega_of(length, 100.0) - deep).abs() < 1e-4,
        "deep: √(πg/L)"
    );
    let shallow = std::f64::consts::PI / length * (drawing::maths::GRAVITY_F64 * 0.2).sqrt();
    assert!(
        (cell_slosh::omega_of(length, 0.2) - shallow).abs() < 0.02,
        "shallow"
    );
    assert_eq!(cell_slosh::omega_of(0.0, 1.0), 0.0, "no box, no swing");
}

#[test]
fn a_sudden_turn_carries_it_then_it_swings_past_level_and_settles() {
    let omega = cell_slosh::omega_of(6.0, 1.0);
    let (carried, _) = cell_slosh::swung(0.0, 0.0, 0.0, TURN, FRAME, omega);
    assert!(
        (carried + TURN - TURN).abs() <= TURN * 0.05,
        "carried with her"
    );
    let tilts = tilts(|time| if time > FRAME { TURN } else { 0.0 }, 30.0, omega);
    let sign = |v: f64| {
        if v > 0.0 {
            1
        } else if v < 0.0 {
            -1
        } else {
            0
        }
    };
    let crossings: Vec<usize> = (1..tilts.len())
        .filter(|&at| sign(tilts[at]) != sign(tilts[at - 1]) && tilts[at - 1] != 0.0)
        .collect();
    assert!(crossings.len() > 4, "swings past level, again and again");
    let half = (crossings[3] - crossings[1]) as f64 * FRAME / 2.0;
    let damped = omega * (1.0 - cell_slosh::DAMPING * cell_slosh::DAMPING).sqrt();
    assert!(
        (half - std::f64::consts::PI / damped).abs() < 0.05,
        "half a swing at its own period"
    );
    let first = tilts[..crossings[1]]
        .iter()
        .fold(0.0f64, |m, t| m.max(t.abs()));
    let last = tilts[tilts.len() - 60..]
        .iter()
        .fold(0.0f64, |m, t| m.max(t.abs()));
    assert!(first > TURN * 0.5, "a swing the size of her turn");
    assert!(last < first * 0.05, "settled in a few swings");
}

#[test]
fn a_slow_turn_leaves_it_level() {
    let omega = cell_slosh::omega_of(6.0, 1.0);
    let most = tilts(|time| TURN * time / 60.0, 60.0, omega)
        .iter()
        .fold(0.0f64, |m, t| m.max(t.abs()));
    assert!(most < TURN * 0.02, "barely off level");
}

/// The world's up in her, trimmed `trim` radians bow up.
fn up(trim: f64) -> Vec3 {
    Vec3::new(trim.sin(), trim.cos(), 0.0)
}

#[test]
fn her_sheet_tilts_and_stays_in_its_box() {
    let (config, _) = sim("", "1701");
    let structure = config.ship.structure.clone().unwrap();
    let cells = CellMap::new(structure);
    let mut cell = 0;
    for each in 1..cells.count() {
        if cells.box_of(each).size.x > cells.box_of(cell).size.x {
            cell = each;
        }
    }

    let aabb = cells.box_of(cell);
    let floor = Vec3::new(
        aabb.position.x + aabb.size.x * 0.5,
        aabb.position.y,
        aabb.position.z + aabb.size.z * 0.5,
    );
    let depth = aabb.size.y * 0.4;
    let cell = cell as usize;
    let mut slosh = CellSlosh::new(&cells);
    slosh.begin(up(0.0), 0.0, 0.0, 10.0);
    assert_eq!(
        slosh.slope(cell, up(0.0).dot(floor) + depth),
        Vec3::ZERO,
        "level at rest"
    );

    // Trimmed TURN bow up in a frame: the water goes with her, sloping up toward her bow.
    let turned = up(TURN);
    let level = turned.dot(floor) + depth;
    slosh.begin(turned, TURN.sin(), 0.0, 10.0 + FRAME);
    let slope = slosh.slope(cell, level);
    assert!(slope.x > 0.0, "carried with her, higher toward her bow");
    let middle = Vec3::new(floor.x, 0.0, floor.z);
    let end = aabb.end();
    for corner in 0..4 {
        let x = if corner & 1 == 0 {
            aabb.position.x
        } else {
            end.x
        };
        let z = if corner & 2 == 0 {
            aabb.position.z
        } else {
            end.z
        };
        let lift = slope.dot(Vec3::new(x - middle.x, 0.0, z - middle.z));
        assert!(
            lift.abs() <= cell_slosh::MOST + 1e-9,
            "no more than MOST at an end"
        );
        assert!(
            level + lift <= turned.dot(Vec3::new(x, end.y, z)) - cell_slosh::SHOWS + 1e-9,
            "never up to the ceiling"
        );
        assert!(
            level + lift
                >= turned.dot(Vec3::new(x, aabb.position.y + CellMap::DRY, z))
                    + cell_slosh::CLEAR_OF_FLOOR
                    - 1e-9,
            "never under the floor"
        );
    }

    slosh.begin(turned, TURN.sin(), 0.0, 20.0);
    assert_eq!(
        slosh.slope(cell, level),
        Vec3::ZERO,
        "a jump in time starts it level"
    );
    slosh.begin(up(0.0), 0.0, 0.0, f64::NAN);
    assert_eq!(
        slosh.slope(cell, up(0.0).dot(floor) + depth),
        Vec3::ZERO,
        "no moment, no slosh"
    );
}

#[test]
fn a_sheet_runs_to_where_its_water_meets_the_floor() {
    let (config, _) = sim("", "1701");
    let structure = config.ship.structure.clone().unwrap();
    let cells = CellMap::new(Arc::clone(&structure));
    let mut cell = 0;
    for each in 1..cells.count() {
        if cells.box_of(each).size.x > cells.box_of(cell).size.x {
            cell = each;
        }
    }

    // Trimmed bow up, the water meets the cell's floor between two of its sheet's stations.
    let aabb = cells.box_of(cell);
    let strips = (aabb.size.x / inner_water::STEP).ceil().max(1.0);
    let spacing = aabb.size.x / strips;
    let meets = aabb.position.x + spacing * ((strips * 0.5).floor() + 0.4);
    let turned = up(0.03);
    let mut levels = vec![-1e9; cells.count() as usize];
    levels[cell as usize] = turned.x * meets + turned.y * (aabb.position.y + CellMap::DRY);
    let mut water = InnerWater::new(structure, None);
    water.show(
        &levels,
        turned,
        0.0,
        Fronts {
            now: None,
            then: None,
            alpha: 1.0,
        },
        f64::NAN,
        None,
    );
    let (corners, _) = water.mesh().to_mesh();
    assert!(!corners.is_empty(), "the cell's water is drawn");
    let furthest = corners
        .iter()
        .map(|corner| corner.pos[0] as f64)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        furthest <= meets + 1e-3 && furthest > meets - 0.02,
        "drawn to {furthest}, its water meets the floor at {meets}"
    );
}

#[test]
fn spans_merge_where_fronts_overlap() {
    let rects = vec![
        Vec4::new(0.0, 0.0, 1.0, 1.0),
        Vec4::new(0.0, 1.5, 1.0, 2.0),
        Vec4::new(0.0, 5.0, 1.0, 6.0),
    ];
    let mut reaches = vec![0.5, 0.5, 0.25];
    let mut spans = Vec::new();
    assert_eq!(front_mask::spans(&rects, &reaches, 0.5, &mut spans, 0.0), 2);
    assert_eq!(spans, vec![-0.5, 2.5, 4.75, 6.25]);
    assert_eq!(front_mask::spans(&rects, &reaches, 1.3, &mut spans, 0.0), 1);
    assert!((spans[0] + 0.4).abs() < 1e-9);
    assert!((spans[1] - 2.4).abs() < 1e-9);
    assert_eq!(front_mask::spans(&rects, &reaches, 1.6, &mut spans, 0.0), 0);
    reaches[0] = -1.0;
    reaches[1] = -1.0;
    assert_eq!(front_mask::spans(&rects, &reaches, 0.5, &mut spans, 0.0), 1);
}

#[test]
fn a_lip_is_a_fronts_water_less_the_water_behind_it() {
    let mut left = Vec::new();
    assert_eq!(
        front_mask::less(&[0.0, 4.0, 6.0, 9.0], &[1.0, 2.0, 3.0, 7.0], &mut left),
        3
    );
    assert_eq!(left, vec![0.0, 1.0, 2.0, 3.0, 7.0, 9.0]);
    assert_eq!(front_mask::less(&[0.0, 4.0], &[-1.0, 5.0], &mut left), 0);
    assert_eq!(front_mask::less(&[0.0, 4.0], &[], &mut left), 1);
}

/// The world's up in her space, and her origin's world height.
fn drawn(pose: &sim::ship_pose::ShipPose) -> (Vec3, f64) {
    (pose.transform.basis.row1, pose.transform.origin.y)
}

#[test]
fn far_water_is_drawn_in_turn_and_kept_between() {
    let (config, schedule) = sim("", "1701");
    let structure = config.ship.structure.clone().unwrap();
    let pose = schedule.pose_at(schedule.hit_tick() + 240 * Ticks::RATE);
    let (up, rise) = drawn(&pose);
    let mut whole = InnerWater::new(Arc::clone(&structure), None);
    whole.show(
        &pose.levels,
        up,
        rise,
        Fronts {
            now: Some(&pose),
            then: Some(&pose),
            alpha: 1.0,
        },
        f64::NAN,
        None,
    );
    let (expected, _) = whole.mesh().to_mesh();
    assert!(!expected.is_empty(), "she has water in her by then");

    let mut seen = InnerWater::new(structure, None);
    let far = Vec3::new(1e4, 0.0, 0.0);
    for frame in 0..inner_water::EVERY * 2 {
        seen.show(
            &pose.levels,
            up,
            rise,
            Fronts {
                now: Some(&pose),
                then: Some(&pose),
                alpha: 1.0,
            },
            f64::NAN,
            Some(far),
        );
        assert_eq!(seen.mesh().counts().0, expected.len(), "frame {frame}");
    }

    let (kept, _) = seen.mesh().to_mesh();
    assert_eq!(kept, expected);
}

/// Corners of the drawn water under her drawn keel or out past her drawn side.
fn past(water: &mut InnerWater, levels: &[f64], shell: &HullShape) -> usize {
    water.show(
        levels,
        Vec3::UP,
        0.0,
        Fronts {
            now: None,
            then: None,
            alpha: 1.0,
        },
        f64::NAN,
        None,
    );
    let (corners, _) = water.mesh().to_mesh();
    corners
        .iter()
        .filter(|corner| {
            let [x, y, z] = corner.pos.map(|v| v as f64);
            let keel = shell.keel(x);
            let breadth = shell.breadth(x, y, if z >= 0.0 { 1 } else { -1 });
            y < keel - 0.01 || (!breadth.is_nan() && z.abs() > breadth + 0.01)
        })
        .count()
}

#[test]
fn no_water_stands_past_her_counter() {
    let layout = common::load_ship("barque");
    let structure = layout.structure.clone().unwrap();
    let shell = Arc::new(HullShape::of(&layout));
    let levels: Vec<f64> = structure
        .cells
        .iter()
        .map(|cell| {
            if cell.name == "aft_peak" {
                cell.high.y - 0.5
            } else {
                -1000.0
            }
        })
        .collect();
    let mut bare = InnerWater::new(Arc::clone(&structure), None);
    assert!(
        past(&mut bare, &levels, &shell) > 0,
        "her data's hull holds water under her counter"
    );
    let mut held = InnerWater::new(structure, Some(Arc::clone(&shell)));
    assert_eq!(
        past(&mut held, &levels, &shell),
        0,
        "her water past her drawn counter"
    );
}

#[test]
fn water_is_fouled_in_her_engine_room_and_the_seas_on_her_open_deck() {
    let structure = common::load_ship("tug").structure.unwrap();
    let painted = |name: &str| -> Vec<usize> {
        let held = |cell: &sim::sinking::flood_cell::FloodCell| {
            if cell.name == name {
                (cell.low.y + cell.high.y) * 0.5
            } else {
                -1000.0
            }
        };
        let levels: Vec<f64> = structure.cells.iter().map(held).collect();
        let mut water = InnerWater::new(Arc::clone(&structure), None);
        let fronts = Fronts {
            now: None,
            then: None,
            alpha: 1.0,
        };
        water.show(&levels, Vec3::UP, 0.0, fronts, f64::NAN, None);
        let (_, paints) = water.mesh().to_mesh();
        let drawn = paints.iter().enumerate().filter(|(_, at)| !at.is_empty());
        drawn.map(|(paint, _)| paint).collect()
    };
    assert_eq!(painted("engine_room"), [inner_water::FOULED_PAINT]);
    let mess = painted("crew_mess");
    assert!(!mess.is_empty() && !mess.contains(&inner_water::FOULED_PAINT));
    assert!(!mess.contains(&inner_water::OPEN_PAINT), "under her decks");
    assert_eq!(painted("towing_deck"), [inner_water::OPEN_PAINT]);
}

#[test]
fn a_spreading_cell_is_drawn_only_where_its_fronts_have_run() {
    let (config, schedule) = sim("", "1701");
    let structure = config.ship.structure.clone().unwrap();
    let mut water = InnerWater::new(Arc::clone(&structure), None);
    let cells = CellMap::new(structure);
    let (mut seen, mut lips, mut checked) = (0, 0, 0);
    let mut tick = schedule.hit_tick() + 1;
    while tick < schedule.hit_tick() + 600 * Ticks::RATE && seen < 40 {
        let pose = schedule.pose_at(tick);
        tick += 5;
        if pose.spread_cells.is_empty() {
            continue;
        }

        seen += 1;
        let (up, rise) = drawn(&pose);
        water.show(
            &pose.levels,
            up,
            rise,
            Fronts {
                now: Some(&pose),
                then: Some(&pose),
                alpha: 1.0,
            },
            f64::NAN,
            None,
        );
        let (corners, paints) = water.mesh().to_mesh();
        for (paint, triangles) in paints.iter().enumerate() {
            if paint == inner_water::LIP_PAINT {
                lips += triangles.len() / 3;
            }

            for t in triangles.chunks(3) {
                let middle = t
                    .iter()
                    .map(|&i| glam::Vec3::from(corners[i as usize].pos))
                    .sum::<glam::Vec3>()
                    / 3.0;
                let ship = Vec3::new(middle.x as f64, middle.y as f64 + 0.05, middle.z as f64);
                let cell = cells.cell_at(ship);
                if cell >= 0
                    && (cell as usize) < pose.spreading.len()
                    && pose.spreading[cell as usize] == 1
                {
                    checked += 1;
                    let margin =
                        pose.fronts
                            .as_ref()
                            .unwrap()
                            .margin(cell, ship.x, ship.z, &pose.reaches);
                    assert!(margin > -inner_water::FINE, "tick {tick}, cell {cell}");
                    if paint == inner_water::LIP_PAINT {
                        assert!(
                            margin < inner_water::LIP + inner_water::FINE,
                            "tick {tick}, cell {cell}"
                        );
                    }
                }
            }
        }
    }

    assert!(lips > 0, "a front's lip is drawn");
    assert!(
        checked > 100,
        "the water of spreading cells is drawn and held to their fronts"
    );
    assert!(seen > 0, "the steamer's water spreads over some floor");
}
