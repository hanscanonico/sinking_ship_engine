//! The iceberg she strikes, drawn where `IcebergPlanner` has it at the drawn tick (Unity's
//! `Iceberg`; the Godot game's Iceberg): on the sea, level, whatever she does — in the frame
//! she lay in as it struck —, and the growlers it has shed afloat round it, rocking. Nothing for
//! a match without a hit, or without the models (tools/models/icebergs.py) in the kit.
//! Presentation only: no collider.
//!
//! **Client glue.** At load, read each part of assets/models/icebergs.glb named in
//! `iceberg_planner::BERGS` and `GROWLERS` into a `Model` (`model_of`: its triangles' corners
//! and normals in the part's own frame, the file's axes as they are), and call `Iceberg::make`;
//! none, draw nothing. `make` plans it at once and starts carving its meshes on a thread of
//! their own (a fifth of a second or so), so no step of the match waits for them. Once
//! `carved()` holds, upload `berg_mesh()` and each `growler_mesh(i)` (carved out of their models,
//! `ice_carving`) in an ice paint (shoal_render's `Ice`, its strengths `ice_carving::ICE_*`), on
//! the open-air layer; draw nothing of it till then. Asked for sooner, the meshes wait for the
//! carving.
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
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;

pub struct Iceberg {
    planner: IcebergPlanner,
    /// From the sea's frame to the world's: her x and z as she lay when it struck, level, the
    /// sea at y = 0.
    sea_to_world: Transform3D,
    /// Its mesh and each growler's, once carved; the thread carving them till then.
    carved: OnceLock<Carved>,
    carving: Mutex<Option<JoinHandle<Carved>>>,
}

/// The berg's mesh and each growler's.
struct Carved {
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
        let berg = BergToCarve {
            shape: planner.shape().to_vec(),
            normals: planner.normals().to_vec(),
            carving: berg_carving(&planner),
        };
        let growlers: Vec<(Vec<Vec3>, Vec<Vec3>, Carving)> = growler_models
            .iter()
            .enumerate()
            .map(|(index, model)| growler_to_carve(&planner, model, index))
            .collect();
        let carve = move || Carved {
            berg: berg.carve(match_seed),
            growlers: growlers
                .iter()
                .enumerate()
                .map(|(index, (corners, normals, carving))| {
                    let mut rng = SeedStreams::derive(match_seed, &format!("growler ice {index}"));
                    ice_carving::carve(corners, normals, carving, &mut rng)
                })
                .collect(),
        };
        let carved = OnceLock::new();
        // Carved on a thread of its own; where none can be had, here.
        let carving = match std::thread::Builder::new()
            .name("berg ice".into())
            .spawn(carve.clone())
        {
            Ok(thread) => Some(thread),
            Err(_) => {
                let _ = carved.set(carve());
                None
            }
        };
        Some(Iceberg {
            planner,
            sea_to_world,
            carved,
            carving: Mutex::new(carving),
        })
    }

    /// Whether its meshes are carved, without waiting for them.
    pub fn carved(&self) -> bool {
        self.ready(false).is_some()
    }

    /// Its meshes: carved, or once carved if `wait`. A carving that failed leaves them empty.
    fn ready(&self, wait: bool) -> Option<&Carved> {
        if let Some(carved) = self.carved.get() {
            return Some(carved);
        }
        let mut carving = self.carving.lock().unwrap_or_else(PoisonError::into_inner);
        if wait || carving.as_ref().is_some_and(JoinHandle::is_finished) {
            if let Some(thread) = carving.take() {
                let carved = thread.join().unwrap_or_else(|_| Carved {
                    berg: (Vec::new(), Vec::new()),
                    growlers: vec![(Vec::new(), Vec::new()); self.planner.floating().len()],
                });
                let _ = self.carved.set(carved);
            }
        }
        self.carved.get()
    }

    fn meshes(&self) -> &Carved {
        match self.ready(true) {
            Some(carved) => carved,
            None => unreachable!("joined, or carved where made"),
        }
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
    /// Waits for the carving if it is not done (`carved`).
    pub fn berg_mesh(&self) -> (&[DrawVertex], &[u32]) {
        let (vertices, order) = &self.meshes().berg;
        (vertices, order)
    }

    /// A growler's mesh, at its size, in its own frame, carved (`ice_carving`). Waits for the
    /// carving if it is not done (`carved`).
    pub fn growler_mesh(&self, index: usize) -> (&[DrawVertex], &[u32]) {
        let (vertices, order) = &self.meshes().growlers[index];
        (vertices, order)
    }
}

/// The berg's faces and how they are carved, handed to the carving's thread.
#[derive(Clone)]
struct BergToCarve {
    shape: Vec<Vec3>,
    normals: Vec<Vec3>,
    carving: Carving,
}

impl BergToCarve {
    /// Carved, with the match's own stream.
    fn carve(&self, match_seed: i64) -> Mesh {
        let mut rng = SeedStreams::derive(match_seed, "berg ice");
        ice_carving::carve(&self.shape, &self.normals, &self.carving, &mut rng)
    }
}

/// How the berg is carved.
fn berg_carving(planner: &IcebergPlanner) -> Carving {
    Carving {
        sea: 0.0,
        height: planner.height,
        above: planner.height,
        blade: Some(planner.spur(0.0).z),
        growler: false,
    }
}

/// A growler's faces at its size and how they are carved (each growler with its own stream,
/// "growler ice N").
fn growler_to_carve(
    planner: &IcebergPlanner,
    model: &Model,
    index: usize,
) -> (Vec<Vec3>, Vec<Vec3>, Carving) {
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
    (corners, model.normals.clone(), carving)
}

/// A model from a part's triangles: corners three a face, each with its normal, in the glTF's
/// own axes (the sea at y = 0, the spur along +z).
pub fn model_of(corners: Vec<Vec3>, normals: Vec<Vec3>) -> Model {
    Model::new(corners, normals)
}
