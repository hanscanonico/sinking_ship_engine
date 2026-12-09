//! The iceberg she strikes, as seen (Unity's `IcebergPlanner`; the Godot game's
//! IcebergPlanner; `iceberg` draws it): one of the bergs of tools/models/icebergs.py, picked by
//! the seed and scaled to her, and where it stands at any tick. From the match's start it looms
//! off the struck side, ahead of her, and closes in; as HOLED strikes, its spur grinds aft along
//! the gash, fore end to aft end, through `GASH_SECONDS`; then it falls astern and away from
//! her, and stays in sight. Every pose is a pure function of (hit, ship, seed, tick), never of
//! frame time, so a restored match shows it where it was (D5). Presentation only. Growlers it
//! has shed float round its foot, on its side away from her, and go where it goes, rocking.
//!
//! Poses are in the sea's frame: her ship-local x and z as she lies before the hit, level, and
//! y over the sea, as the sim names its axes. The berg's own frame has the sea at y = 0 and its
//! spur pointing along +z, toward her.
//!
//! **Client glue.** None directly: `Iceberg` holds it.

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

/// How long the spur grinds along the gash, in seconds.
pub const GASH_SECONDS: f64 = 7.0;
/// How far off the gash's fore end it first looms, at least and in her lengths; and how far off
/// her bow line it bears as it closes in, in degrees.
pub const LOOM_LEAST: f64 = 150.0;
pub(crate) const LOOM_LENGTHS: f64 = 1.4;
pub(crate) const LOOM_BEARING_DEG: f64 = 22.0;
/// How far astern of the gash's aft end it drifts off to, at least and in her lengths; its
/// bearing off her stern line; the least speed it gathers toward, in metres a second; and how
/// far it turns as it goes, in degrees.
pub const DRIFT_LEAST: f64 = 110.0;
pub(crate) const DRIFT_LENGTHS: f64 = 1.0;
pub(crate) const DRIFT_BEARING_DEG: f64 = 18.0;
pub(crate) const DRIFT_SPEED: f64 = 2.5;
pub(crate) const DRIFT_TURN_DEG: f64 = 35.0;
/// How high it towers over the sea, as a share of her top deck's height over it, at least and
/// at most; how deep it goes under, as a share of its height, never deeper than `SEA_SHARE` of
/// the sea there; and how far its foot stands under that depth.
pub(crate) const TOWERS_LEAST: f64 = 1.4;
pub(crate) const TOWERS_MOST: f64 = 1.8;
pub(crate) const DRAUGHT: f64 = 2.0;
pub const SEA_SHARE: f64 = 0.9;
pub const FOOT: f64 = 1.05;
/// The least height of her top deck over the sea it is measured against, in metres.
pub(crate) const DECK_LEAST: f64 = 3.0;
/// The bergs, one picked a match, each modelled `BERG_HEIGHT` metres over the sea.
pub const BERGS: [&str; 3] = ["berg_tabular", "berg_drydock", "berg_wedge"];
pub const BERG_HEIGHT: f64 = 10.0;
/// How near two of a model's points along +z stand to be its spur's blade, in metres.
pub(crate) const BLADE_NEAR: f64 = 0.01;
/// The spur: how far over the gash's shallowest point and under its deepest its blade runs, how
/// close it lies to the sea at most, and how far its body stands off her shell.
pub(crate) const BLADE_OVER: f64 = 0.4;
pub(crate) const BLADE_UNDER: f64 = 1.0;
pub(crate) const BLADE_TOP: f64 = -0.3;
pub const CLEAR: f64 = 0.4;
/// The growlers: their models, the span of one at most at `BERG_HEIGHT`'s measure, how much
/// bigger or smaller than the berg's scale, how many, how far out as a share of the most a berg
/// spreads, and how far round from straight away from her, either way, in degrees.
pub const GROWLERS: [&str; 3] = ["growler_a", "growler_b", "growler_c"];
pub(crate) const GROWLER_SPAN: f64 = 2.4;
pub(crate) const GROWLER_SIZE_LEAST: f64 = 0.6;
pub(crate) const GROWLER_SIZE_MOST: f64 = 1.5;
pub const GROWLER_COUNT_LEAST: i32 = 5;
pub const GROWLER_COUNT_MOST: i32 = 8;
pub(crate) const GROWLER_OUT_LEAST: f64 = 1.45;
pub(crate) const GROWLER_OUT_MOST: f64 = 2.4;
pub(crate) const GROWLER_ARC_DEG: f64 = 80.0;
pub(crate) const SPREAD_MOST: f64 = 0.85;
/// How much of a growler's height stands over the sea (#232).
pub const GROWLER_FREEBOARD: f64 = 0.2;
/// How far a growler rocks on the swell, in degrees, how often, in hertz, and how much faster
/// or slower one rocks than the next, at most, as a share.
pub(crate) const GROWLER_ROCK_DEG: f64 = 4.0;
pub(crate) const GROWLER_ROCK_HZ: f64 = 0.2;
pub(crate) const GROWLER_ROCK_SPREAD: f64 = 0.25;

/// A berg or a growler as modelled: its faces, three corners each, in its own frame at
/// `BERG_HEIGHT`'s measure; each corner's normal; and its bounds. From a glTF part of
/// icebergs.glb its points are the file's own (x, y, z): the sea at y = 0, the spur along +z.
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

    /// Its spur's blade: the corners furthest along +z.
    pub(crate) fn blade_z(&self) -> f64 {
        self.most.z
    }

    /// Halfway up the blade.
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

/// A growler: its model, where it floats in the berg's frame, its turn, its size, its rocking's
/// phase about x and z, and its pace.
#[derive(Clone, Debug, PartialEq)]
pub struct Growler {
    pub model: String,
    pub at: Vec3,
    pub yaw: f64,
    pub size: f64,
    pub phase_x: f64,
    pub phase_z: f64,
    pub pace: f64,
}

pub struct IcebergPlanner {
    /// Ticks: the strike, and the end of the scrape.
    pub hit_tick: i32,
    pub scrape_end: i32,
    /// The model it is drawn from, of `BERGS`; how high it towers, how wide it stands out from
    /// its middle at most, and how deep it goes, in metres.
    pub berg: &'static str,
    pub height: f64,
    pub radius: f64,
    pub depth: f64,
    side: i32,
    line: Vec<Vec3>,
    loom: f64,
    drift: f64,
    scrape_speed: f64,
    reach: f64,
    blade_low: f64,
    blade_high: f64,
    shape: Vec<Vec3>,
    normals: Vec<Vec3>,
    growlers: Vec<Growler>,
}

impl IcebergPlanner {
    /// The berg a hit, struck at a tick, makes on her layout in the match of a seed: its spur
    /// running along the trace — the gash on her shell, aft to fore, ship-local — or, without
    /// one, along the hit's own line on her shell; under at most a sea that deep. The models are
    /// asked for by name, of `BERGS` and `GROWLERS`.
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
        let line_length = length(&line);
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
        let mut planner = IcebergPlanner {
            hit_tick: struck,
            scrape_end,
            berg,
            height,
            radius,
            depth,
            side,
            loom: LOOM_LEAST.max(ship_length * LOOM_LENGTHS),
            drift: DRIFT_LEAST.max(ship_length * DRIFT_LENGTHS),
            scrape_speed: line_length / (scrape_end - struck).max(1) as f64,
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

    /// The berg of a schedule's hit on her layout in the match of a seed, along the gash it
    /// struck; none when nothing strikes her.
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

    /// Its faces, three corners each, in its own frame (spur along +z, the sea at y = 0).
    pub fn shape(&self) -> &[Vec3] {
        &self.shape
    }

    /// Each corner's normal, in `shape`'s order: as modelled, but flat across a face the spur's
    /// blade was drawn out on.
    pub fn normals(&self) -> &[Vec3] {
        &self.normals
    }

    /// The growlers floating round it, as the seed has them.
    pub fn floating(&self) -> &[Growler] {
        &self.growlers
    }

    /// The struck side: 1 starboard, -1 port.
    pub fn side(&self) -> i32 {
        self.side
    }

    /// The spur's blade, in its own frame: the point of it at a height over the sea.
    pub fn spur(&self, y: f64) -> Vec3 {
        Vec3::new(0.0, y.max(self.blade_low).min(self.blade_high), self.reach)
    }

    /// Where a growler floats at a tick, in the berg's frame, on the sea, and how it is turned:
    /// its yaw and its rocking.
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

    /// Where it stands at a tick, in the sea's frame: on the sea, its spur's blade wherever the
    /// spur is then.
    pub fn pose_at(&self, tick: f64) -> Transform3D {
        let at = self.spur_at(tick);
        let basis = Basis::from_axis_angle(Vec3::UP, self.yaw(tick));
        let origin = at - basis * Vec3::new(0.0, 0.0, self.reach);
        Transform3D::new(basis, Vec3::new(origin.x, 0.0, origin.z))
    }

    /// Where the point of its spur is at a tick, in the sea's frame: on the gash as it scrapes
    /// along it, at the gash's height there.
    pub fn spur_at(&self, tick: f64) -> Vec3 {
        let hit = self.hit_tick as f64;
        if tick < hit {
            let share = clamp01((hit - tick) / hit.max(1.0));
            // Closing in at the speed it scrapes at when it strikes, and faster further off.
            let even = clamp01(self.scrape_speed * hit.max(1.0) / self.loom);
            let off = self.loom * (even * share + (1.0 - even) * share * share);
            let bearing = LOOM_BEARING_DEG * PI / 180.0;
            return self.line[0]
                + Vec3::new(bearing.cos(), 0.0, self.side as f64 * bearing.sin()) * off;
        }

        if tick <= self.scrape_end as f64 {
            return along(
                &self.line,
                (tick - hit) / ((self.scrape_end - self.hit_tick).max(1) as f64),
            );
        }

        let gone = self.drift * self.gone(tick);
        let away = DRIFT_BEARING_DEG * PI / 180.0;
        self.line[self.line.len() - 1]
            + Vec3::new(-away.cos(), 0.0, self.side as f64 * away.sin()) * gone
    }

    /// How far it has gone of its drift at a tick after the scrape, 0…1: 1 − e^(−kt)·(1 + (k − a)t).
    fn gone(&self, tick: f64) -> f64 {
        let since = tick - self.scrape_end as f64;
        let scraped = self.scrape_speed / self.drift;
        let pace = self.scrape_speed.max(DRIFT_SPEED / Ticks::RATE as f64) / self.drift;
        1.0 - (-pace * since).exp() * (1.0 + (pace - scraped) * since)
    }

    /// Which way it faces at a tick: its spur toward her, turning as it drifts off.
    fn yaw(&self, tick: f64) -> f64 {
        let mut yaw = if self.side == 1 { PI } else { 0.0 };
        if tick > self.scrape_end as f64 {
            yaw += self.side as f64 * DRIFT_TURN_DEG * PI / 180.0 * self.gone(tick);
        }

        yaw
    }

    /// Builds its faces from a model: scaled to its height, nothing under its foot, and the
    /// spur's blade standing a standoff out past the rest over the sea toward her.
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

        // A face drawn out to the blade lies flat as it now lies, facing the way it was modelled to.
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

    /// Floats its growlers round its foot as the seed has them, each on its side away from her,
    /// out past the most a berg spreads, and none crowding another.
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

/// Her shell's line where a hit strikes her, aft to fore, ship-local: for a hit without a gash.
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

/// How far out from her middle she stands at an x along her, anywhere up her side.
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

fn length(points: &[Vec3]) -> f64 {
    points.windows(2).map(|w| w[0].distance_to(w[1])).sum()
}

fn along(points: &[Vec3], share: f64) -> Vec3 {
    let mut left = length(points) * clamp01(share);
    for w in points.windows(2) {
        let step = w[0].distance_to(w[1]);
        if left <= step && step > 0.0 {
            return w[0].lerp(w[1], left / step);
        }

        left -= step;
    }

    points[points.len() - 1]
}
