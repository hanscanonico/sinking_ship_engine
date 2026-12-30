//! Carved on a thread of its own; its meshes wait for it, so ask off the window's thread.

use crate::ice_carving::{self, Carving};
use crate::iceberg_planner::{IcebergPlanner, Model};
use crate::mesh_builder::DrawVertex;
use shoal_os::thread::JoinHandle;
use sim::basis::Basis;
use sim::seed_streams::SeedStreams;
use sim::ship_layout::ShipLayout;
use sim::sink_schedule::SinkSchedule;
use sim::ticks::Ticks;
use sim::transform3d::Transform3D;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

pub struct Iceberg {
    planner: IcebergPlanner,
    /// Her x and z as she lay when it struck, level, the sea at y = 0.
    sea_to_world: Transform3D,
    carved: OnceLock<Carved>,
    carving: Mutex<Option<JoinHandle<Carved>>>,
}

struct Carved {
    berg: Mesh,
    growlers: Vec<Mesh>,
}

type Mesh = (Vec<DrawVertex>, Vec<u32>);

/// Each growler in the berg's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub berg: Transform3D,
    pub growlers: Vec<Transform3D>,
}

/// The sea going by her, in the world's x and z.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stream {
    /// Metres since the match began.
    pub gone: glam::Vec2,
    /// Metres a second.
    pub going: glam::Vec2,
    /// Of her own full way, how fast she goes ahead.
    pub way: f32,
}

impl Iceberg {
    /// None when nothing strikes her.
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
        // Where no thread can be had, carved here.
        let carving = match shoal_os::thread::Builder::new()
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

    /// Waits for the carving; one that failed leaves them empty.
    fn meshes(&self) -> &Carved {
        if let Some(carved) = self.carved.get() {
            return carved;
        }
        let mut carving = self.carving.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(thread) = carving.take() {
            let carved = thread.join().unwrap_or_else(|_| Carved {
                berg: (Vec::new(), Vec::new()),
                growlers: vec![(Vec::new(), Vec::new()); self.planner.floating().len()],
            });
            let _ = self.carved.set(carved);
        }
        match self.carved.get() {
            Some(carved) => carved,
            None => unreachable!("joined, or carved where made"),
        }
    }

    pub fn planner(&self) -> &IcebergPlanner {
        &self.planner
    }

    /// `tick` may be fractional, for a frame drawn between two.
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

    /// The water it lies in, which goes by her as it does (ADR 0611).
    pub fn stream(&self, tick: f64) -> Stream {
        let lies = |tick: f64| {
            let at = self.sea_to_world * self.planner.pose_at(tick).origin;
            glam::DVec2::new(at.x, at.z)
        };
        let here = lies(tick);
        Stream {
            gone: (here - lies(0.0)).as_vec2(),
            going: ((lies(tick + 1.0) - here) * Ticks::RATE as f64).as_vec2(),
            way: self.planner.way(tick) as f32,
        }
    }

    /// Waits for the carving if it is not done.
    pub fn berg_mesh(&self) -> (&[DrawVertex], &[u32]) {
        let (vertices, order) = &self.meshes().berg;
        (vertices, order)
    }

    /// Waits for the carving if it is not done.
    pub fn growler_mesh(&self, index: usize) -> (&[DrawVertex], &[u32]) {
        let (vertices, order) = &self.meshes().growlers[index];
        (vertices, order)
    }
}

#[derive(Clone)]
struct BergToCarve {
    shape: Vec<Vec3>,
    normals: Vec<Vec3>,
    carving: Carving,
}

impl BergToCarve {
    fn carve(&self, match_seed: i64) -> Mesh {
        let mut rng = SeedStreams::derive(match_seed, "berg ice");
        ice_carving::carve(&self.shape, &self.normals, &self.carving, &mut rng)
    }
}

fn berg_carving(planner: &IcebergPlanner) -> Carving {
    Carving {
        sea: 0.0,
        height: planner.height,
        above: planner.height,
        blade: Some(planner.spur(0.0).z),
        growler: false,
    }
}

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
