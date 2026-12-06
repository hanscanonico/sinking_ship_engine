//! The iceberg she strikes, drawn where `IcebergPlanner` has it at the drawn tick (Unity's
//! `Iceberg`; the Godot game's Iceberg): on the sea, level, whatever she does — in the frame
//! she lay in as it struck —, and the growlers it has shed afloat round it, rocking. Nothing for
//! a match without a hit, or without the models (tools/models/icebergs.py) in the kit.
//! Presentation only: no collider.
//!
//! **Client glue.** At load, read each part of assets/models/icebergs.glb named in
//! `iceberg_planner::BERGS` and `GROWLERS` into a `Model` (`model_of`: its triangles' corners
//! and normals in the part's own frame, the file's axes as they are), and call `Iceberg::make`;
//! none, draw nothing (`make` carves its meshes, some tens of milliseconds: call it off the
//! drawing thread). Upload `berg_mesh()` and each `growler_mesh(i)` (carved out of their models,
//! `ice_carving`) in an ice paint (shoal_render's `Ice`, its strengths `ice_carving::ICE_*`), on
//! the open-air layer.
//! Each frame call `show(tick)` with the drawn tick (a fraction between two) and draw the berg at
//! the returned world transform and each growler at the berg's transform times its own.

use crate::ice_carving::{self, Carving};
use crate::iceberg_planner::{IcebergPlanner, Model};
use crate::mesh_builder::DrawVertex;
use sim::basis::Basis;
use sim::seed_streams::SeedStreams;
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
    /// Its mesh and each growler's, carved as it is made.
    berg: Mesh,
    growlers: Vec<Mesh>,
}

/// A mesh's corners, three a face, and their order.
type Mesh = (Vec<DrawVertex>, Vec<u32>);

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
        let growler_models: Vec<Model> = planner
            .floating()
            .iter()
            .map(|g| {
                cache
                    .entry(g.model.clone())
                    .or_insert_with(|| models(&g.model))
                    .clone()
            })
            .collect();
        let berg = carve_berg(&planner, match_seed);
        let growlers = growler_models
            .iter()
            .enumerate()
            .map(|(index, model)| carve_growler(&planner, model, index, match_seed))
            .collect();
        Some(Iceberg {
            planner,
            sea_to_world,
            berg,
            growlers,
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

    /// The berg's mesh: its faces in its own frame, carved (`ice_carving`), its spur's blade
    /// left where the planner has it.
    pub fn berg_mesh(&self) -> (&[DrawVertex], &[u32]) {
        (&self.berg.0, &self.berg.1)
    }

    /// A growler's mesh, at its size, in its own frame, carved (`ice_carving`).
    pub fn growler_mesh(&self, index: usize) -> (&[DrawVertex], &[u32]) {
        let (vertices, order) = &self.growlers[index];
        (vertices, order)
    }
}

/// The berg's faces carved, with the match's own stream.
fn carve_berg(planner: &IcebergPlanner, match_seed: i64) -> Mesh {
    let carving = Carving {
        sea: 0.0,
        height: planner.height,
        above: planner.height,
        blade: Some(planner.spur(0.0).z),
        growler: false,
    };
    let mut rng = SeedStreams::derive(match_seed, "berg ice");
    ice_carving::carve(planner.shape(), planner.normals(), &carving, &mut rng)
}

/// A growler's faces at its size carved, each growler with its own stream.
fn carve_growler(planner: &IcebergPlanner, model: &Model, index: usize, match_seed: i64) -> Mesh {
    let growler = &planner.floating()[index];
    let size = growler.size;
    let corners: Vec<Vec3> = model.corners.iter().map(|&c| c * size).collect();
    let carving = Carving {
        sea: -growler.at.y,
        height: (model.most.y - model.least.y) * size,
        above: model.most.y * size + growler.at.y,
        blade: None,
        growler: true,
    };
    let mut rng = SeedStreams::derive(match_seed, &format!("growler ice {index}"));
    ice_carving::carve(&corners, &model.normals, &carving, &mut rng)
}

/// A model from a part's triangles: corners three a face, each with its normal, in the glTF's
/// own axes (the sea at y = 0, the spur along +z).
pub fn model_of(corners: Vec<Vec3>, normals: Vec<Vec3>) -> Model {
    Model::new(corners, normals)
}
