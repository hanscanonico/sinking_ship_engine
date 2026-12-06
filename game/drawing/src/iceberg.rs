//! The iceberg she strikes, drawn where `IcebergPlanner` has it at the drawn tick (Unity's
//! `Iceberg`; the Godot game's Iceberg): on the sea, level, whatever she does — in the frame
//! she lay in as it struck —, and the growlers it has shed afloat round it, rocking. Nothing for
//! a match without a hit, or without the models (tools/models/icebergs.py) in the kit.
//! Presentation only: no collider.
//!
//! **Client glue.** At load, read each part of assets/models/icebergs.glb named in
//! `iceberg_planner::BERGS` and `GROWLERS` into a `Model` (`model_of`: its triangles' corners
//! and normals in the part's own frame, the file's axes as they are), and call `Iceberg::make`;
//! none, draw nothing. Upload `berg_mesh()` and each `growler_mesh(i)` in the kit's `ice`
//! finish (assets SOURCES: snow_02 under a pale blue tint, 3 m a tile), on the open-air layer.
//! Each frame call `show(tick)` with the drawn tick (a fraction between two) and draw the berg at
//! the returned world transform and each growler at the berg's transform times its own.

use crate::iceberg_planner::{IcebergPlanner, Model};
use crate::mesh_builder::DrawVertex;
use sim::basis::Basis;
use sim::ship_layout::ShipLayout;
use sim::sink_schedule::SinkSchedule;
use sim::transform3d::Transform3D;
use sim::vec3::Vec3;
use std::collections::BTreeMap;

pub struct Iceberg {
    planner: IcebergPlanner,
    /// From the sea's frame to the world's: her x and z as she lay when it struck, level, the
    /// sea at y = 0.
    sea_to_world: Transform3D,
    growler_models: Vec<Model>,
}

/// Where the berg and its growlers stand this frame: the berg in the world, each growler in
/// the berg's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub berg: Transform3D,
    pub growlers: Vec<Transform3D>,
}

impl Iceberg {
    /// The berg of a schedule's hit on her layout in the match of a seed; none when nothing
    /// strikes her.
    pub fn make(
        schedule: &SinkSchedule,
        layout: &ShipLayout,
        match_seed: i64,
        models: &dyn Fn(&str) -> Model,
    ) -> Option<Iceberg> {
        let structure = layout.structure.as_ref()?;
        let planner = IcebergPlanner::for_match(schedule, layout, match_seed, models)?;
        let struck = schedule.pose_at(schedule.hit_tick()).transform;
        let bow = Vec3::new(struck.basis.row0.x, 0.0, struck.basis.row2.x).normalized();
        let at_sea = struck * Vec3::new(0.0, structure.waterline_y, 0.0);
        let across = bow.cross(Vec3::UP);
        // Its columns are her bow, up and her starboard side; the constructor takes rows.
        let level = Basis::new(
            Vec3::new(bow.x, 0.0, across.x),
            Vec3::new(bow.y, 1.0, across.y),
            Vec3::new(bow.z, 0.0, across.z),
        );
        let sea_to_world = Transform3D::new(level, Vec3::new(at_sea.x, 0.0, at_sea.z));
        let mut cache: BTreeMap<String, Model> = BTreeMap::new();
        let growler_models = planner
            .floating()
            .iter()
            .map(|g| {
                cache
                    .entry(g.model.clone())
                    .or_insert_with(|| models(&g.model))
                    .clone()
            })
            .collect();
        Some(Iceberg {
            planner,
            sea_to_world,
            growler_models,
        })
    }

    pub fn planner(&self) -> &IcebergPlanner {
        &self.planner
    }

    /// Where it stands at a tick — a fraction between two for a frame drawn between them.
    pub fn show(&self, tick: f64) -> Shown {
        Shown {
            berg: self.sea_to_world * self.planner.pose_at(tick),
            growlers: (0..self.planner.floating().len())
                .map(|index| {
                    let (at, turn) = self.planner.growler_at(index, tick);
                    Transform3D::new(turn, at)
                })
                .collect(),
        }
    }

    /// The berg's mesh: its faces in its own frame.
    pub fn berg_mesh(&self) -> (Vec<DrawVertex>, Vec<u32>) {
        faces(self.planner.shape(), self.planner.normals(), 1.0)
    }

    /// A growler's mesh, at its size, in its own frame.
    pub fn growler_mesh(&self, index: usize) -> (Vec<DrawVertex>, Vec<u32>) {
        let model = &self.growler_models[index];
        faces(
            &model.corners,
            &model.normals,
            self.planner.floating()[index].size,
        )
    }
}

/// A model from a part's triangles: corners three a face, each with its normal, in the glTF's
/// own axes (the sea at y = 0, the spur along +z).
pub fn model_of(corners: Vec<Vec3>, normals: Vec<Vec3>) -> Model {
    Model::new(corners, normals)
}

/// A mesh of faces, three corners each, scaled by a size: laid out on the ice a metre to a unit
/// along the two axes each face lies nearest. Wound as given: a face's front is (b − a) × (c − a).
pub fn faces(corners: &[Vec3], normals: &[Vec3], size: f64) -> (Vec<DrawVertex>, Vec<u32>) {
    let mut vertices = Vec::with_capacity(corners.len());
    for (at, &[a, b, c]) in corners.as_chunks::<3>().0.iter().enumerate() {
        let [a, b, c] = [a * size, b * size, c * size];
        let across = (b - a).cross(c - a);
        let (x, y, z) = (across.x.abs(), across.y.abs(), across.z.abs());
        let axis = if x >= y && x >= z {
            0
        } else if y >= z {
            1
        } else {
            2
        };
        for corner in 0..3 {
            let point = corners[at * 3 + corner] * size;
            let normal = normals[at * 3 + corner].normalized();
            let uv = match axis {
                0 => [point.z as f32, point.y as f32],
                1 => [point.x as f32, point.z as f32],
                _ => [point.x as f32, point.y as f32],
            };
            let tangent = if axis == 0 {
                [0.0, 0.0, 1.0, 1.0]
            } else {
                [1.0, 0.0, 0.0, 1.0]
            };
            vertices.push(DrawVertex {
                pos: [point.x as f32, point.y as f32, point.z as f32],
                normal: [normal.x as f32, normal.y as f32, normal.z as f32],
                tangent,
                uv,
            });
        }
    }

    let order = (0..vertices.len() as u32).collect();
    (vertices, order)
}
