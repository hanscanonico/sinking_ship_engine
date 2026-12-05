//! StillPointsTests: StillPoints answers for every point of her what ShipPose and Surfaces
//! answer for it (D7) — its height in the world, whether it is wet and how far it stands above
//! its water, pose after pose: level and heeled, dry, flooded and with no cells at all — and
//! again for a pose it read before, or one with another CellMap.

mod common;

use std::sync::Arc;

use common::deck;
use indexmap::IndexMap;
use sim::sinking::{CellMap, SeaPhysics};
use sim::{Basis, ShipLayout, ShipPose, SimMath, StillPoints, Surfaces, Transform3D, Vec3};

/// Points through the steamer and round her, a metre apart along, half a metre up and across:
/// in her cells, on their floors and ceilings, and out in the sea.
fn points() -> Vec<Vec3> {
    let mut points = Vec::new();
    for along in 0..44 {
        for up in 0..28 {
            for across in 0..26 {
                points.push(Vec3::new(
                    -21.5 + along as f64,
                    -6.5 + (up as f64 * 0.5),
                    -6.5 + (across as f64 * 0.5),
                ));
            }
        }
    }

    points
}

/// A turn with every number of it the 32-bit float a Godot Basis keeps.
fn held(turn: Basis) -> Basis {
    Basis::new(turn.row0.held(), turn.row1.held(), turn.row2.held())
}

/// Godot's Basis.from_euler(Vector3(x, 0, z)): the turn about z, then the one about x.
fn turn(x_rad: f64, z_rad: f64) -> Basis {
    held(
        Basis::from_axis_angle(Vec3::RIGHT, x_rad)
            * Basis::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), z_rad),
    )
}

/// HeldPose.Flooded: her level, the sea so many metres over her main deck, each cell's water
/// where waters has it (and its pocket's head after it), else on its floor.
fn flooded(layout: &ShipLayout, sea: f64, waters: &IndexMap<String, Vec<f64>>) -> ShipPose {
    let origin = -sea;
    let mut pose = ShipPose::new(
        layout.freeboard + sea,
        0.0,
        0.0,
        Transform3D::new(Basis::IDENTITY, Vec3::new(0.0, origin, 0.0).held()),
    );
    let structure = layout.structure.clone().expect("a structure");
    let physics = SeaPhysics::load_default(&deck::root()).expect("the sea");
    let atmosphere = physics.air_pressure / (physics.sea_density * physics.gravity);
    pose.cells = Some(Arc::new(CellMap::new(Arc::clone(&structure))));
    for cell in &structure.cells {
        let water = waters.get(&cell.name).cloned().unwrap_or(vec![cell.low.y]);
        pose.levels.push(water[0] + origin);
        pose.pockets.push(if water.len() > 1 {
            atmosphere + water[1]
        } else {
            0.0
        });
    }

    pose
}

/// The steamer's cells flooded in turn to their middles and a hand over their floors, the sea
/// so many metres over her main deck, the pose turned by a heel and a trim about her middle.
fn pose(layout: &ShipLayout, sea: f64, heel_deg: f64, trim_deg: f64) -> ShipPose {
    let mut waters = IndexMap::new();
    let structure = layout.structure.clone().expect("a structure");
    for (index, cell) in structure.cells.iter().enumerate() {
        if index % 3 == 0 {
            waters.insert(
                cell.name.clone(),
                vec![SimMath::lerp(cell.low.y, cell.high.y, 0.5)],
            );
        } else if index % 3 == 1 {
            waters.insert(cell.name.clone(), vec![cell.low.y + 0.1]);
        }
    }

    let held = flooded(layout, sea, &waters);
    let turned = turn(SimMath::deg_to_rad(heel_deg), SimMath::deg_to_rad(trim_deg));
    let mut pose = ShipPose::new(
        held.sink,
        trim_deg,
        heel_deg,
        Transform3D::new(turned, held.transform.origin),
    );
    pose.cells = held.cells.clone();
    pose.levels = held.levels.clone();
    pose.pockets = held.pockets.clone();
    pose
}

/// How many points a StillPoints answers otherwise than a pose and surfaces do, having read the pose.
fn differing(
    still: &mut StillPoints,
    points: &[Vec3],
    pose: &Arc<ShipPose>,
    surfaces: &Surfaces,
) -> usize {
    still.read(pose);
    let mut differing = 0;
    for (index, &point) in points.iter().enumerate() {
        let index = index as i32;
        if still.world_height(index) != pose.world_height(point)
            || still.wet(index) != surfaces.wet(point, pose)
            || still.above_water(index) != pose.above_water(point)
            || (!pose.levels.is_empty() && still.cell(index) != pose.cell_at(point))
        {
            differing += 1;
        }
    }

    differing
}

fn steamer() -> (Arc<ShipLayout>, Surfaces) {
    let layout = Arc::new(deck::layout("steamer"));
    let surfaces = deck::surfaces(&layout);
    (layout, surfaces)
}

#[test]
fn every_point_answers_as_the_pose_and_its_surfaces_do() {
    let (layout, surfaces) = steamer();
    let points = points();
    let mut still = StillPoints::new(&points);
    let poses = [
        Arc::new(flooded(&layout, -layout.freeboard, &IndexMap::new())),
        Arc::new(pose(&layout, -2.0, 0.0, 0.0)),
        Arc::new(pose(&layout, -1.0, 7.0, -2.5)),
        Arc::new(pose(&layout, 0.5, -12.0, 4.0)),
    ];
    let mut wet = 0;
    for pose in &poses {
        assert_eq!(differing(&mut still, &points, pose, &surfaces), 0);
        for index in 0..points.len() as i32 {
            wet += usize::from(still.wet(index));
        }
    }

    assert!(
        wet > points.len() / 10,
        "a fair share of the points are wet"
    );
    assert_eq!(
        differing(&mut still, &points, &poses[1], &surfaces),
        0,
        "and for a pose read again"
    );
}

#[test]
fn a_pose_with_no_cells_has_her_in_the_sea() {
    let (_, surfaces) = steamer();
    let points = points();
    let mut still = StillPoints::new(&points);
    let pose = Arc::new(ShipPose::new(
        0.0,
        0.0,
        3.0,
        Transform3D::new(held(Basis::from_axis_angle(Vec3::RIGHT, 0.05)), Vec3::ZERO),
    ));
    assert_eq!(differing(&mut still, &points, &pose, &surfaces), 0);
}

#[test]
fn another_cell_map_is_looked_through_afresh() {
    // A piece of her, or another frame, reads its own CellMap: the points' cells are found
    // again in it, not taken from the last.
    let (layout, surfaces) = steamer();
    let points = points();
    let mut still = StillPoints::new(&points);
    let first = Arc::new(pose(&layout, -1.0, 3.0, 1.0));
    assert_eq!(differing(&mut still, &points, &first, &surfaces), 0);
    let mut other = pose(&layout, -1.0, 3.0, 1.0);
    other.cells = Some(Arc::new(CellMap::new_to_ship(
        layout.structure.clone().unwrap(),
        held(Basis::from_axis_angle(Vec3::UP, SimMath::PI)),
    )));
    let other = Arc::new(other);
    assert_eq!(
        differing(&mut still, &points, &other, &surfaces),
        0,
        "and in another's"
    );
}

#[test]
fn every_point_read_at_once_is_wet_as_each_asked_alone() {
    let (layout, _) = steamer();
    let points = points();
    let mut still = StillPoints::new(&points);
    let mut wet = 0;
    for pose in [
        Arc::new(pose(&layout, -2.0, 0.0, 0.0)),
        Arc::new(pose(&layout, 0.5, -12.0, 4.0)),
    ] {
        still.read(&pose);
        let all = still.wet_all();
        let mut differing = 0;
        for (index, &one) in all.iter().enumerate() {
            differing += usize::from((one == 1) != still.wet(index as i32));
            wet += one as usize;
        }

        assert_eq!(differing, 0, "every point as asked alone");
    }

    assert!(wet > 0, "some of them wet");
}
