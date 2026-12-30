//! The berg she strikes, its pose a pure function of (hit, ship, seed, tick); spur along +z.

use crate::gash_planner;
use crate::maths::clamp01;
use sim::basis::Basis;
use sim::seed_streams::SeedStreams;
use sim::ship_layout::ShipLayout;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::iceberg_hit::IcebergHit;
use sim::sinking::ship_structure::ShipStructure;
use sim::ticks::Ticks;
use sim::transform3d::Transform3D;
use sim::vec3::Vec3;
use std::f64::consts::PI;

pub const GASH_SECONDS: f64 = 7.0;
/// Her way till the ice is near, m/s: at least, and by the root of her length in metres (ADR 0611).
pub const CRUISE_LEAST: f64 = 4.5;
pub const CRUISE_BY_LENGTH: f64 = 0.7;
/// Seconds her engines go astern before it strikes.
pub(crate) const ASTERN_SECONDS: f64 = 8.0;
/// Off her bow line: as it comes to the gash, as it leaves it, and once she is clear of it.
pub(crate) const LOOM_BEARING_DEG: f64 = 22.0;
pub(crate) const DRIFT_BEARING_DEG: f64 = 15.0;
pub(crate) const RUNS_BEARING_DEG: f64 = 4.0;
/// Of her length, how far from the gash she is clear of it.
pub(crate) const CLEAR_LENGTHS: f64 = 0.5;
/// Metres astern of the gash's aft end at least, in her lengths; the least m/s gathered toward.
pub const DRIFT_LEAST: f64 = 110.0;
pub(crate) const DRIFT_LENGTHS: f64 = 1.0;
pub(crate) const DRIFT_SPEED: f64 = 2.5;
pub(crate) const DRIFT_TURN_DEG: f64 = 35.0;
/// In her top deck's height over the sea; its draught in its own height, capped by the sea's.
pub(crate) const TOWERS_LEAST: f64 = 1.4;
pub(crate) const TOWERS_MOST: f64 = 1.8;
pub(crate) const DRAUGHT: f64 = 2.0;
pub const SEA_SHARE: f64 = 0.9;
pub const FOOT: f64 = 1.05;
pub(crate) const DECK_LEAST: f64 = 3.0;
/// One picked a match, each modelled `BERG_HEIGHT` metres over the sea.
pub const BERGS: [&str; 3] = ["berg_tabular", "berg_drydock", "berg_wedge"];
pub const BERG_HEIGHT: f64 = 10.0;
/// Metres along +z from a model's furthest point that still count as its spur's blade.
pub(crate) const BLADE_NEAR: f64 = 0.01;
/// The blade over the gash's shallowest point and under its deepest; never nearer the sea.
pub(crate) const BLADE_OVER: f64 = 0.4;
pub(crate) const BLADE_UNDER: f64 = 1.0;
pub(crate) const BLADE_TOP: f64 = -0.3;
/// Its body off her shell.
pub const CLEAR: f64 = 0.4;
pub const GROWLERS: [&str; 3] = ["growler_a", "growler_b", "growler_c"];
/// The most one spans at `BERG_HEIGHT`'s measure.
pub(crate) const GROWLER_SPAN: f64 = 2.4;
pub(crate) const GROWLER_SIZE_LEAST: f64 = 0.6;
pub(crate) const GROWLER_SIZE_MOST: f64 = 1.5;
pub const GROWLER_COUNT_LEAST: i32 = 5;
pub const GROWLER_COUNT_MOST: i32 = 8;
/// In `SPREAD_MOST` of its height; the arc either side of straight away from her.
pub(crate) const GROWLER_OUT_LEAST: f64 = 1.45;
pub(crate) const GROWLER_OUT_MOST: f64 = 2.4;
pub(crate) const GROWLER_ARC_DEG: f64 = 80.0;
pub(crate) const SPREAD_MOST: f64 = 0.85;
pub const GROWLER_FREEBOARD: f64 = 0.2;
/// Spread: the most one rocks faster or slower than the next, as a share.
pub(crate) const GROWLER_ROCK_DEG: f64 = 4.0;
pub(crate) const GROWLER_ROCK_HZ: f64 = 0.2;
pub(crate) const GROWLER_ROCK_SPREAD: f64 = 0.25;

/// Triangles at `BERG_HEIGHT`'s measure, as icebergs.glb has them: sea at y = 0, spur along +z.
#[derive(Clone, Debug)]
pub struct Model {
    pub corners: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub least: Vec3,
    pub most: Vec3,
}

impl Model {
    pub fn new(corners: Vec<Vec3>, normals: Vec<Vec3>) -> Model {
        let mut least = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut most = -least;
        for &corner in &corners {
            least = least.min(corner);
            most = most.max(corner);
        }

        Model {
            corners,
            normals,
            least,
            most,
        }
    }

    pub(crate) fn blade_z(&self) -> f64 {
        self.most.z
    }

    pub(crate) fn blade_middle(&self) -> f64 {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for corner in &self.corners {
            if corner.z > self.blade_z() - BLADE_NEAR {
                low = low.min(corner.y);
                high = high.max(corner.y);
            }
        }

        (low + high) * 0.5
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Growler {
    pub model: String,
    /// In the berg's frame.
    pub at: Vec3,
    pub yaw: f64,
    pub size: f64,
    pub phase_x: f64,
    pub phase_z: f64,
    pub pace: f64,
}

pub struct IcebergPlanner {
    pub hit_tick: i32,
    pub scrape_end: i32,
    pub height: f64,
    pub radius: f64,
    pub depth: f64,
    side: i32,
    line: Vec<Vec3>,
    clear: f64,
    drift: f64,
    /// Metres a tick.
    cruise: f64,
    scrape_speed: f64,
    reach: f64,
    blade_low: f64,
    blade_high: f64,
    shape: Vec<Vec3>,
    normals: Vec<Vec3>,
    growlers: Vec<Growler>,
}

impl IcebergPlanner {
    /// Its spur runs along `trace` (the gash, aft to fore, ship-local), else the hit's own line.
    pub fn new(
        hit: &IcebergHit,
        struck: i32,
        layout: &ShipLayout,
        match_seed: i64,
        models: &dyn Fn(&str) -> Model,
        trace: Option<&[Vec3]>,
        sea_depth: f64,
    ) -> IcebergPlanner {
        let structure = layout.structure.as_ref().expect("a ship with a structure");
        let scrape_end = struck + Ticks::from_seconds(GASH_SECONDS);
        let side = if hit.side >= 0 { 1 } else { -1 };
        let line: Vec<Vec3> = match trace {
            Some(trace) if trace.len() >= 2 => trace.to_vec(),
            _ => hit_line(hit, structure),
        };
        let line: Vec<Vec3> = line
            .iter()
            .rev()
            .map(|p| Vec3::new(p.x, p.y - structure.waterline_y, p.z))
            .collect();
        let line_length = gash_planner::length(&line);
        let (aft, fore) = span(structure);
        let ship_length = fore - aft;
        let mut rng = SeedStreams::derive(match_seed, "iceberg");
        let deck = (top_deck(layout) - structure.waterline_y).max(DECK_LEAST);
        let height = deck * rng.randf_range(TOWERS_LEAST, TOWERS_MOST);
        let berg = BERGS[rng.randi_range(0, BERGS.len() as i32 - 1) as usize];
        let model = models(berg);
        let radius = (model.most.x - model.least.x) * 0.5 * height / BERG_HEIGHT;
        let mut depth = height * DRAUGHT;
        if sea_depth.is_finite() && sea_depth > 0.0 {
            depth = depth.min(sea_depth * SEA_SHARE);
        }

        let (mut shallowest, mut deepest, mut standoff) =
            (f64::NEG_INFINITY, f64::INFINITY, 0.0f64);
        for point in &line {
            shallowest = shallowest.max(point.y);
            deepest = deepest.min(point.y);
            standoff = standoff.max(beam_at(structure, point.x) - point.z * side as f64);
        }

        let blade_low = (deepest - BLADE_UNDER).max(-depth * 0.85);
        let blade_high = (shallowest + BLADE_OVER)
            .min(BLADE_TOP)
            .max(blade_low + 0.2);
        let scrape_speed = line_length / (scrape_end - struck).max(1) as f64;
        let cruise = CRUISE_LEAST.max(CRUISE_BY_LENGTH * ship_length.sqrt()) / Ticks::RATE as f64;
        let mut planner = IcebergPlanner {
            hit_tick: struck,
            scrape_end,
            height,
            radius,
            depth,
            side,
            clear: (ship_length * CLEAR_LENGTHS).max(1.0),
            drift: DRIFT_LEAST.max(ship_length * DRIFT_LENGTHS),
            // A long gash is run along faster than she would steam.
            cruise: cruise.max(scrape_speed),
            scrape_speed,
            line,
            reach: 0.0,
            blade_low,
            blade_high,
            shape: Vec::new(),
            normals: Vec::new(),
            growlers: Vec::new(),
        };
        planner.build(&model, standoff + CLEAR);
        planner.float_growlers(match_seed, models);
        planner
    }

    pub(crate) fn for_match(
        schedule: &SinkSchedule,
        layout: &ShipLayout,
        match_seed: i64,
        models: &dyn Fn(&str) -> Model,
    ) -> Option<IcebergPlanner> {
        let hit = schedule.hit()?;
        layout.structure.as_ref()?;
        let damage = schedule.damage();
        Some(IcebergPlanner::new(
            &hit,
            schedule.hit_tick(),
            layout,
            match_seed,
            models,
            damage.as_ref().map(|d| d.trace.as_slice()),
            damage.as_ref().map_or(f64::INFINITY, |d| d.sea_depth),
        ))
    }

    /// Triangles in its own frame (spur along +z, the sea at y = 0).
    pub fn shape(&self) -> &[Vec3] {
        &self.shape
    }

    /// As modelled, but flat across a face drawn out to the spur's blade.
    pub fn normals(&self) -> &[Vec3] {
        &self.normals
    }

    pub fn floating(&self) -> &[Growler] {
        &self.growlers
    }

    /// In its own frame.
    pub fn spur(&self, y: f64) -> Vec3 {
        Vec3::new(0.0, y.max(self.blade_low).min(self.blade_high), self.reach)
    }

    /// In the berg's frame.
    pub fn growler_at(&self, index: usize, tick: f64) -> (Vec3, Basis) {
        let growler = &self.growlers[index];
        let swing = 2.0 * PI * GROWLER_ROCK_HZ * growler.pace * tick / Ticks::RATE as f64;
        let rock = GROWLER_ROCK_DEG * PI / 180.0;
        let tilt = Basis::from_axis_angle(
            Vec3::new(1.0, 0.0, 0.0),
            rock * (swing + growler.phase_x).sin(),
        ) * Basis::from_axis_angle(
            Vec3::new(0.0, 0.0, 1.0),
            rock * (swing * 1.3 + growler.phase_z).sin(),
        );
        (
            growler.at,
            tilt * Basis::from_axis_angle(Vec3::UP, growler.yaw),
        )
    }

    /// In the sea's frame: her level pre-hit x, z; y up.
    pub fn pose_at(&self, tick: f64) -> Transform3D {
        let at = self.spur_at(tick);
        let basis = Basis::from_axis_angle(Vec3::UP, self.yaw(tick));
        let origin = at - basis * Vec3::new(0.0, 0.0, self.reach);
        Transform3D::new(basis, Vec3::new(origin.x, 0.0, origin.z))
    }

    pub fn spur_at(&self, tick: f64) -> Vec3 {
        let hit = self.hit_tick as f64;
        if tick < hit {
            let ahead = self.ahead(hit - tick);
            let aside = self.aside(ahead, LOOM_BEARING_DEG);
            return self.line[0] + Vec3::new(ahead, 0.0, self.side as f64 * aside);
        }

        if tick <= self.scrape_end as f64 {
            return gash_planner::along(
                &self.line,
                clamp01((tick - hit) / ((self.scrape_end - self.hit_tick).max(1) as f64)),
            );
        }

        let gone = self.drift * self.gone(tick);
        let aside = self.aside(gone, DRIFT_BEARING_DEG);
        self.line[self.line.len() - 1] + Vec3::new(-gone, 0.0, self.side as f64 * aside)
    }

    /// Metres she has yet to go to the ice, `left` ticks before it strikes.
    fn ahead(&self, left: f64) -> f64 {
        let astern = ASTERN_SECONDS * Ticks::RATE as f64;
        let slowing = left.min(astern);
        let faster = slowing * slowing / (2.0 * astern) + left - slowing;
        self.scrape_speed * left + (self.cruise - self.scrape_speed) * faster
    }

    /// Metres off her side, so far along her from the gash: she turns to clear it, then runs on.
    fn aside(&self, along: f64, bearing_deg: f64) -> f64 {
        let slope = |degrees: f64| (degrees * PI / 180.0).tan();
        let runs = slope(RUNS_BEARING_DEG);
        let turned = clamp01(along / self.clear);
        runs * along + (slope(bearing_deg) - runs) * self.clear * turned * (1.0 - 0.5 * turned)
    }

    /// Of her own full way, how fast she goes ahead: 0 at rest.
    pub fn way(&self, tick: f64) -> f64 {
        clamp01((self.pose_at(tick).origin.x - self.pose_at(tick + 1.0).origin.x) / self.cruise)
    }

    /// Of its drift, 0..1: 1 − e^(−kt)·(1 + (k − a)t), leaving at the speed it scraped.
    fn gone(&self, tick: f64) -> f64 {
        let since = tick - self.scrape_end as f64;
        let scraped = self.scrape_speed / self.drift;
        let pace = self.scrape_speed.max(DRIFT_SPEED / Ticks::RATE as f64) / self.drift;
        1.0 - (-pace * since).exp() * (1.0 + (pace - scraped) * since)
    }

    fn yaw(&self, tick: f64) -> f64 {
        let mut yaw = if self.side == 1 { PI } else { 0.0 };
        if tick > self.scrape_end as f64 {
            yaw += self.side as f64 * DRIFT_TURN_DEG * PI / 180.0 * self.gone(tick);
        }

        yaw
    }

    /// The spur's blade stands `standoff` out past the rest over the sea toward her.
    fn build(&mut self, model: &Model, standoff: f64) {
        let scale = self.height / BERG_HEIGHT;
        let inboard = model
            .corners
            .iter()
            .filter(|c| c.y >= 0.0)
            .fold(f64::NEG_INFINITY, |m, c| m.max(c.z * scale));
        self.reach = inboard + standoff;
        let foot = -self.depth * FOOT;
        let blade_z = model.blade_z();
        let blade_middle = model.blade_middle();
        let mut drawn_out = std::collections::BTreeSet::new();
        for (index, &corner) in model.corners.iter().enumerate() {
            let mut point = corner * scale;
            if corner.z > blade_z - BLADE_NEAR {
                let y = if corner.y > blade_middle {
                    self.blade_high
                } else {
                    self.blade_low
                };
                point = Vec3::new(0.0, y, self.reach);
                drawn_out.insert(index / 3);
            }

            self.shape.push(point.with_y(point.y.max(foot)));
        }

        // A face drawn out to the blade lies flat, facing the way it was modelled to.
        self.normals = model.normals.clone();
        for face in drawn_out {
            let at = face * 3;
            if at + 2 >= self.shape.len() {
                continue;
            }

            let a = self.shape[at];
            let mut flat = (self.shape[at + 1] - a).cross(self.shape[at + 2] - a);
            if flat.length_squared() < 1e-12 {
                continue;
            }

            flat = flat.normalized();
            let was = model.normals[at] + model.normals[at + 1] + model.normals[at + 2];
            if flat.dot(was) < 0.0 {
                flat = -flat;
            }

            self.normals[at..at + 3].fill(flat);
        }
    }

    fn float_growlers(&mut self, match_seed: i64, models: &dyn Fn(&str) -> Model) {
        let mut rng = SeedStreams::derive(match_seed, "growlers");
        let count = rng.randi_range(GROWLER_COUNT_LEAST, GROWLER_COUNT_MOST) as usize;
        let scale = self.height / BERG_HEIGHT;
        let spread = SPREAD_MOST * self.height;
        let arc = GROWLER_ARC_DEG * PI / 180.0;
        let mut attempt = 0;
        while attempt < count * 8 && self.growlers.len() < count {
            attempt += 1;
            let model = GROWLERS[rng.randi_range(0, GROWLERS.len() as i32 - 1) as usize];
            let size = scale * rng.randf_range(GROWLER_SIZE_LEAST, GROWLER_SIZE_MOST);
            let bearing = rng.randf_range(-arc, arc);
            let out = spread * rng.randf_range(GROWLER_OUT_LEAST, GROWLER_OUT_MOST);
            let shape = models(model);
            let tall = (shape.most.y - shape.least.y) * size;
            let over = GROWLER_FREEBOARD * tall - shape.most.y * size;
            let growler = Growler {
                model: model.to_string(),
                at: Vec3::new(bearing.sin() * out, over, -bearing.cos() * out),
                size,
                yaw: rng.randf_range(0.0, 2.0 * PI),
                phase_x: rng.randf_range(0.0, 2.0 * PI),
                phase_z: rng.randf_range(0.0, 2.0 * PI),
                pace: 1.0 + rng.randf_range(-GROWLER_ROCK_SPREAD, GROWLER_ROCK_SPREAD),
            };
            let clear = self.growlers.iter().all(|other| {
                let room = (growler.size + other.size) * GROWLER_SPAN * 0.5f64.sqrt();
                growler.at.distance_to(other.at) >= room
            });
            if clear {
                self.growlers.push(growler);
            }
        }
    }
}

/// For a hit without a gash: aft to fore, ship-local.
fn hit_line(hit: &IcebergHit, structure: &ShipStructure) -> Vec<Vec3> {
    let steps = ((hit.length / 2.0).ceil() as i32).max(1);
    (0..=steps)
        .map(|step| {
            let x = hit.start_x + hit.length * step as f64 / steps as f64;
            let y = structure.waterline_y - hit.depth_at(x);
            let mut z = structure
                .section_at(x)
                .map_or(f64::NAN, |section| section.shell_at(y, hit.side));
            if z.is_nan() {
                z = half_beam(structure) * hit.side as f64;
            }

            Vec3::new(x, y, z)
        })
        .collect()
}

/// Anywhere up her side.
pub fn beam_at(structure: &ShipStructure, x: f64) -> f64 {
    match structure.section_at(x) {
        Some(section) => section.outline.iter().fold(0.0, |m, p| m.max(p.x.abs())),
        None => half_beam(structure),
    }
}

fn half_beam(structure: &ShipStructure) -> f64 {
    structure
        .sections
        .iter()
        .flat_map(|section| section.outline.iter())
        .fold(0.0, |m, p| m.max(p.x.abs()))
}

fn span(structure: &ShipStructure) -> (f64, f64) {
    let (mut aft, mut fore) = (f64::INFINITY, f64::NEG_INFINITY);
    for section in &structure.sections {
        aft = aft.min(section.x - section.length * 0.5);
        fore = fore.max(section.x + section.length * 0.5);
    }

    if aft < fore {
        (aft, fore)
    } else {
        (0.0, 0.0)
    }
}

fn top_deck(layout: &ShipLayout) -> f64 {
    let top = layout
        .platforms
        .iter()
        .fold(f64::NEG_INFINITY, |m, p| m.max(p.height));
    if top.is_infinite() {
        layout.structure.as_ref().map_or(0.0, |s| s.waterline_y)
    } else {
        top
    }
}
