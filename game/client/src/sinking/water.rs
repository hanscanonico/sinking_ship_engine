//! Her water inside, pours and pockets, meshed off-thread per piece (ADR 0016, ADR 0028).

use super::plan::{SinkingPlan, WaterOf};
use super::water_look::*;
use crate::seen::Seen;
use drawing::burst_look::BurstLook;
use drawing::flood_field::{FloodField, Flooding, Head, Wader};
use drawing::flood_mesh::{self, FloodMesher, WetDecks};
use drawing::flood_soundings::Soundings;
use drawing::flood_spray::{self, Burst, FloodSpray};
use drawing::inner_pours::{self, InnerPours, Placed, Shape};
use drawing::inner_water::{self, Fronts, InnerWater};
use drawing::mesh_builder::FloodMesh;
use drawing::pocket_plan::PocketPlan;
use drawing::pour_body::Body;
use drawing::pour_plan::PourPlan;
use drawing::pour_spray::{self, Foot, PourSpray, Stream};
use drawing::water_flow::{Landing, WaterFlow};
use drawing::{axes, flood_ripples};
use glam::{Mat4, Vec2, Vec3};
use shoal_render::{
    lumens_to_candela, ripple_column, DrawItem, LightKind, LocalLight, MaterialHandle, MeshData,
    MeshHandle, Renderer, RippleDeck, RippleMap, Vertex, Wet, WetLayer, WetMap, LAYER_INSIDE,
    LAYER_NO_SEA, LAYER_OPEN_AIR, RIPPLE_WALL,
};
use sim::currents::Currents;
use sim::ticks::Ticks;
use std::sync::Arc;

/// Seconds a frame's pours age at most, so a seek bursts no bubbles at once (Unity's `MostPoured`).
const MOST_POURED: f64 = 0.1;

/// Metres over the sea's face its lap wets her plating.
const WET_REACH: f32 = 0.6;

/// Open air soaked up to `WET_REACH` (ADR 0048); inside dry, as her water there is drawn.
pub fn sea_wet(layers: u32) -> Wet {
    if layers & LAYER_OPEN_AIR != 0 {
        Wet::sea(1.0, WET_REACH)
    } else {
        Wet::DRY
    }
}

/// Lit as her rooms are, water on a deck under the sky is black at night.
fn water_layers(open: bool) -> u32 {
    LAYER_NO_SEA | if open { LAYER_OPEN_AIR } else { LAYER_INSIDE }
}

/// Seconds back from the last frame's match time that make a seek.
pub(super) const SEEK: f64 = 1.0;

/// Pour mesh kinds: a fall or froth, plus `OUTDOOR` for the open air.
pub const POURS: usize = 4;
pub const FALL: usize = 0;
pub const FROTH: usize = 1;
pub const OUTDOOR: usize = 2;

struct PieceWater {
    water: InnerWater,
    /// None till it is made: the sheets stand for it.
    flood: Option<FloodField>,
    mesher: FloodMesher,
    pours: InnerPours,
    bursts: Vec<BurstLook>,
}

/// In its ship space: a sheet mesh per `inner_water::PAINTS`, a pour mesh per `POURS`.
#[derive(Default)]
pub struct WaterMeshes {
    pub sheets: Vec<MeshData>,
    pub pours: Vec<MeshData>,
    /// Her decks' water near the eye: a room's, a pocket's (ADR 0159), the fouled, that under the sky.
    pub flood: [MeshData; FLOODS],
    pub wet: WetDecks,
    pub ripples: Vec<flood_ripples::RippleDeck>,
    pub soundings: Soundings,
    /// Where its pours land, in its ship space.
    pub feet: Vec<Foot>,
    /// Its water in the air, there too.
    pub streams: Vec<Stream>,
    pub bursts: Vec<Burst>,
}

pub const FLOODS: usize = 4;
const OPEN_FLOOD: usize = 3;

struct PieceJob {
    index: usize,
    levels: Vec<f64>,
    up: sim::Vec3,
    rise: f64,
    then: Arc<sim::ship_pose::ShipPose>,
    now: Arc<sim::ship_pose::ShipPose>,
    alpha: f64,
    /// The eye in the piece's ship space.
    seen: sim::Vec3,
    waders: Vec<Wader>,
    /// Over those of its own pours.
    landings: Vec<Landing>,
    heads: Vec<Head>,
    pours: Vec<Body>,
}

/// What a film says of her water, over the match's own (ADR 0369); ship space.
#[derive(Clone, Debug, Default)]
pub struct Told {
    pub stands: Vec<Stands>,
    /// Where water falls, how much (m³/s) and how fast (m/s).
    pub falls: Vec<(sim::Vec3, f64, f64)>,
    pub waders: Vec<Wader>,
    pub heads: Vec<Head>,
    pub pours: Vec<Pour>,
}

/// Water thrown in through a hole in her.
#[derive(Clone, Copy, Debug)]
pub struct Pour {
    pub mouth: sim::Vec3,
    /// Into her.
    pub forward: sim::Vec3,
    pub width: f64,
    pub deep: f64,
    /// Metres it carries by when it has fallen to the floor.
    pub thrown: f64,
    /// Seconds since it burst in.
    pub since: f64,
}

/// A film's pours' openings, and under: a room's needles are over it.
const TOLD: i32 = -100;

/// The cells reaching into a box, their water's face through a point.
#[derive(Clone, Copy, Debug)]
pub struct Stands {
    /// Its lowest corner and its highest.
    pub within: [sim::Vec3; 2],
    pub face: sim::Vec3,
}

impl Stands {
    fn holds(&self, (low, high): (sim::Vec3, sim::Vec3)) -> bool {
        let [from, to] = self.within;
        (low.x < to.x && high.x > from.x)
            && (low.y < to.y && high.y > from.y)
            && (low.z < to.z && high.z > from.z)
    }
}

fn within_cell(at: sim::Vec3, (low, high): &(sim::Vec3, sim::Vec3)) -> bool {
    (low.x..=high.x).contains(&at.x)
        && (low.y - 0.5..=high.y).contains(&at.y)
        && (low.z..=high.z).contains(&at.z)
}

impl Told {
    /// Its pours into a piece's cells, each cut to its own.
    fn pours(&self, cells: &[(sim::Vec3, sim::Vec3)]) -> Vec<Body> {
        let body = |(pour, opening): (&Pour, i32)| {
            let out = pour.mouth + pour.forward * 0.3;
            let &(low, high) = cells.iter().find(|cell| within_cell(out, cell))?;
            Some(Body {
                opening,
                mouth: pour.mouth,
                up: sim::Vec3::UP,
                forward: pour.forward,
                width: pour.width,
                deep: pour.deep,
                tall: (pour.mouth.y - low.y).max(0.05),
                thrown: pour.thrown,
                lands: 1.0,
                room: sim::aabb::Aabb::new(low, high - low),
                clock: pour.since as f32,
            })
        };
        let openings = (0..).map(|at| TOLD - at);
        self.pours.iter().zip(openings).filter_map(body).collect()
    }

    fn landings(&self, cells: &[(sim::Vec3, sim::Vec3)]) -> Vec<Landing> {
        let landing = |&(at, flow, speed): &(sim::Vec3, f64, f64)| {
            let cell = cells.iter().position(|cell| within_cell(at, cell))? as i32;
            Some(Landing {
                cell,
                at,
                flow,
                speed,
            })
        };
        self.falls.iter().filter_map(landing).collect()
    }
}

struct Job {
    pieces: Vec<PieceJob>,
    seconds: f64,
    poured: f32,
    /// A replay sought back.
    clear_pours: bool,
    /// Every field planned first.
    whole: bool,
}

struct Built {
    meshes: Vec<(usize, WaterMeshes)>,
    /// The eye's pocket: its piece, its point in that piece's ship space, its reach.
    pocket: Option<(usize, sim::Vec3, f64)>,
    /// Per piece, whether its `FloodField` was made.
    flooding: Vec<bool>,
}

/// Aside in the game (a Titanic's flooded cells take ms to sheet), in turn in the tests.
enum Builder {
    InTurn(Vec<Option<PieceWater>>),
    Aside {
        jobs: std::sync::mpsc::Sender<Job>,
        built: std::sync::mpsc::Receiver<Built>,
        /// None is sent until the last is built.
        busy: bool,
    },
}

impl Builder {
    /// Whether it took the job, and what is built; aside it takes one once the last is back.
    fn give(&mut self, job: Job, framed: bool) -> (bool, Vec<Built>) {
        match self {
            Builder::InTurn(pieces) => (true, vec![build(pieces, job)]),
            Builder::Aside { jobs, built, busy } => {
                let mut came: Vec<Built> = built.try_iter().collect();
                *busy &= came.is_empty();
                let sent = !*busy && !job.pieces.is_empty() && jobs.send(job).is_ok();
                if sent {
                    let done = if framed { built.recv().ok() } else { None };
                    *busy = done.is_none();
                    came.extend(done);
                }
                (sent, came)
            }
        }
    }

    /// The newest job first, one waiting behind it dropped; ends when the water is dropped.
    fn aside(mut pieces: Vec<Option<PieceWater>>, waters: Vec<Option<WaterOf>>) -> Builder {
        let (jobs, inbox) = std::sync::mpsc::channel::<Job>();
        let (outbox, built) = std::sync::mpsc::channel();
        // A Titanic's fields take seconds to plan.
        let (made, fields) = std::sync::mpsc::channel();
        let planning = shoal_os::thread::Builder::new()
            .name("her decks' water".into())
            .spawn(move || {
                for (index, of) in waters.iter().enumerate() {
                    let Some(of) = of else { continue };
                    if made.send((index, flood_field(of))).is_err() {
                        break;
                    }
                }
            });
        if let Err(why) = planning {
            log::error!("water: no thread to plan her decks' water, none spreads on them: {why}");
        }
        let building = shoal_os::thread::Builder::new()
            .name("her water".into())
            .spawn(move || {
                while let Ok(mut job) = inbox.recv() {
                    while let Ok(newer) = inbox.try_recv() {
                        job = newer;
                    }
                    let mut take = |(index, field): (usize, FloodField)| {
                        if let Some(Some(piece)) = pieces.get_mut(index) {
                            piece.flood = Some(field);
                        }
                    };
                    if job.whole {
                        fields.iter().for_each(&mut take);
                    } else {
                        fields.try_iter().for_each(&mut take);
                    }
                    if outbox.send(build(&mut pieces, job)).is_err() {
                        break;
                    }
                }
            });
        if let Err(why) = building {
            log::error!("water: no thread to build her water, none is drawn inside her: {why}");
        }
        Builder::Aside {
            jobs,
            built,
            busy: false,
        }
    }
}

fn build(pieces: &mut [Option<PieceWater>], job: Job) -> Built {
    if job.clear_pours {
        for piece in pieces.iter_mut().flatten() {
            piece.pours.clear();
        }
    }
    let mut built = Built {
        meshes: Vec::with_capacity(job.pieces.len()),
        pocket: None,
        flooding: (pieces.iter())
            .map(|piece| piece.as_ref().is_some_and(|piece| piece.flood.is_some()))
            .collect(),
    };
    for piece in job.pieces {
        let Some(Some(water)) = pieces.get_mut(piece.index) else {
            continue;
        };
        // The pours first: where they land, their water spreads (ADR 0055).
        water.pours.show(
            &piece.levels,
            &piece.then,
            &piece.now,
            piece.up,
            piece.rise,
            job.poured,
        );
        let landings = [&water.pours.pours().landings[..], &piece.landings].concat();
        if let Some(flow) = water.water.flow_mut() {
            flow.under(Arc::clone(&piece.now), &landings);
        }
        if let Some(flood) = &mut water.flood {
            flood.show(&Flooding {
                levels: &piece.levels,
                up: piece.up,
                rise: piece.rise,
                pose: &piece.now,
                seconds: job.seconds,
                eye: piece.seen,
                waders: &piece.waders,
                landings: &landings,
                heads: &piece.heads,
            });
            let cells = 0..piece.levels.len();
            water
                .water
                .cover(cells.map(|cell| flood.covers(cell)).collect());
        }
        water.water.show(
            &piece.levels,
            piece.up,
            piece.rise,
            Fronts {
                now: Some(&piece.now),
                then: Some(&piece.then),
                alpha: piece.alpha,
            },
            job.seconds,
            Some(piece.seen),
        );
        let mut meshes = WaterMeshes::default();
        let (vertices, parts) = water.water.mesh().to_mesh();
        split(bytemuck::cast_slice(&vertices), &parts, &mut meshes.sheets);
        let mut poured = water.pours.pours().clone();
        let straining = water.bursts.iter();
        let needles = straining.flat_map(|look| look.needles(job.seconds));
        poured.bodies.extend(needles.chain(piece.pours));
        let mut stepped = [(Vec::new(), Vec::new()), (Vec::new(), Vec::new())];
        if let Some(flood) = &water.flood {
            let look_of = |cell: usize| {
                if flood.open(cell) {
                    OPEN_FLOOD
                } else if piece.now.pockets.get(cell).is_some_and(|&held| held > 0.0) {
                    1
                } else if flood.fouled(cell) {
                    2
                } else {
                    0
                }
            };
            water.mesher.read(flood, piece.seen);
            meshes.flood = [0, 1, 2, OPEN_FLOOD].map(|look| {
                let mut made = FloodMesh::default();
                let takes = |cell| look_of(cell) == look;
                let falls = &mut stepped[usize::from(look == OPEN_FLOOD)];
                made.falls = std::mem::take(falls);
                water.mesher.add(flood, piece.seen, takes, &mut made);
                *falls = std::mem::take(&mut made.falls);
                MeshData {
                    vertices: bytemuck::cast_slice(&made.vertices).to_vec(),
                    indices: made.indices,
                }
            });
            meshes.wet = WetDecks::read(flood);
            meshes.ripples = flood_ripples::read(flood, axes::point(piece.seen));
            meshes.soundings = Soundings::read(flood, axes::point(piece.seen));
            let over = |at| meshes.soundings.over(axes::point(at));
            inner_pours::off_the_stairs(&mut poured.placed, |at| flood.on_stair(at));
            inner_pours::cut_to_drawn(&mut poured.placed, over);
            inner_pours::land_on_drawn(&mut poured, over);
        }
        for look in &water.bursts {
            let since = job.seconds - look.bursts;
            let through = |body: &Body| body.opening >= 0 && look.holds(axes::point(body.mouth));
            // Its levels are a tick ahead of the time drawn; till it bursts, only its leak runs.
            let leaks = |body: &Body| (body.width as f32) < look.half.x;
            poured
                .bodies
                .retain(|body| since > 0.0 || leaks(body) || !through(body));
            let burst = poured.bodies.iter_mut().filter(|body| through(body));
            for body in burst.filter(|_| since > 0.0) {
                body.run_for(since);
            }
        }
        for body in poured.bodies.iter_mut().filter(|body| body.opening <= TOLD) {
            body.run_for(f64::from(body.clock));
        }
        meshes.feet = pour_spray::feet(&poured);
        meshes.streams = pour_spray::streams(&poured);
        if let Some(flood) = &water.flood {
            meshes.bursts = flood_spray::bursts(flood, axes::point(piece.seen));
        }
        pour_meshes(&poured.placed, &mut meshes.pours);
        for (kind, (vertices, indices)) in [FALL, FALL + OUTDOOR].into_iter().zip(&stepped) {
            let falls = &mut meshes.pours[kind];
            let first = falls.vertices.len() as u32;
            falls
                .vertices
                .extend_from_slice(bytemuck::cast_slice(vertices));
            falls.indices.extend(indices.iter().map(|i| first + i));
        }
        // Last of the mesh, so drawn over the steps' falls under it.
        for body in &poured.bodies {
            body_mesh(body, &mut meshes.pours[FALL]);
        }
        if built.pocket.is_none() {
            if let Some((at, reach)) = water.pours.light_pocket(piece.seen) {
                built.pocket = Some((piece.index, at, reach));
            }
        }
        built.meshes.push((piece.index, meshes));
    }
    built
}

#[derive(Default)]
pub struct SinkingWater {
    builder: Option<Builder>,
    /// Per piece, whether it has a structure.
    has: Vec<bool>,
    pub meshes: Vec<WaterMeshes>,
    /// Builds come back: the GPU rewrites the meshes when it moves.
    pub made: u64,
    pub drawn: Vec<(usize, Mat4)>,
    /// The eye's pocket light in the world, and its reach.
    pub pocket: Option<(Vec3, f32)>,
    pocket_in: Option<(usize, sim::Vec3, f64)>,
    poured_at: Option<f64>,
    spray: Option<(PourSpray, FloodSpray)>,
    sprayed_at: f64,
    /// `SinkingScene::ran_on`.
    pub ran_on: f64,
    /// Per piece.
    room_bursts: Vec<Vec<BurstLook>>,
    flooding: Vec<bool>,
    /// Each frame waits for its own build.
    pub framed: bool,
    /// Per piece, its cells' lowest and highest corners.
    cells: Vec<Vec<(sim::Vec3, sim::Vec3)>>,
    pub told: Option<Told>,
}

impl SinkingWater {
    pub fn of(plan: &SinkingPlan) -> SinkingWater {
        let mut pieces: Vec<Option<PieceWater>> = plan
            .waters
            .iter()
            .map(|of| of.as_ref().map(piece_water))
            .collect();
        let has = pieces.iter().map(Option::is_some).collect();
        let meshes = pieces.iter().map(|_| WaterMeshes::default()).collect();
        let waters = plan.waters.iter();
        let bursts = waters.map(|of| of.as_ref().map_or_else(Vec::new, |of| of.bursts.clone()));
        let builder = if cfg!(test) {
            for (piece, of) in pieces.iter_mut().zip(&plan.waters) {
                if let (Some(piece), Some(of)) = (piece, of) {
                    piece.flood = Some(flood_field(of));
                }
            }
            Builder::InTurn(pieces)
        } else {
            Builder::aside(pieces, plan.waters.clone())
        };
        let cells = plan.waters.iter().map(|of| {
            let structure = of.as_ref().and_then(|of| of.layout.structure.as_ref());
            let cells = structure.map_or(&[][..], |structure| &structure.cells);
            cells.iter().map(|cell| (cell.low, cell.high)).collect()
        });
        SinkingWater {
            builder: Some(builder),
            cells: cells.collect(),
            has,
            meshes,
            spray: Some((PourSpray::new(0x5EA), FloodSpray::new(0xF10))),
            room_bursts: bursts.collect(),
            ..Default::default()
        }
    }

    /// A piece drawn whose water has not come back whole yet: a shot waits for it.
    pub fn waiting(&self) -> bool {
        let made = |piece: usize| self.flooding.get(piece).copied().unwrap_or(false);
        self.drawn.iter().any(|&(piece, _)| !made(piece))
    }

    /// The meshes drawn are the last build's: a build or two behind the frame.
    pub fn show(
        &mut self,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        standing: &[i32],
        matrices: &[Mat4],
        eye: Vec3,
    ) {
        let tick = then.tick as f64 + alpha * (now.tick - then.tick) as f64;
        let seconds = tick * Ticks::SECONDS_PER_TICK;
        let (poured, clear_pours) = match self.poured_at {
            Some(at) if seconds < at - SEEK => (0.0, true),
            Some(at) => ((seconds - at).clamp(0.0, MOST_POURED), false),
            None => (0.0, false),
        };
        self.drawn.clear();
        let mut job = Job {
            pieces: Vec::new(),
            seconds,
            poured: poured as f32,
            clear_pours,
            whole: self.framed,
        };
        for &piece in standing {
            let index = piece.max(0) as usize;
            let (Some(true), Some(&matrix)) = (self.has.get(index).copied(), matrices.get(index))
            else {
                continue;
            };
            let piece_then = then.pose.of_piece(piece);
            let piece_now = now.pose.of_piece(piece);
            if piece_now.levels.is_empty() {
                continue;
            }
            let mut levels: Vec<f64> = piece_now
                .levels
                .iter()
                .enumerate()
                .map(|(cell, &level)| {
                    let before = piece_then.levels.get(cell).copied().unwrap_or(level);
                    before + (level - before) * alpha
                })
                .collect();
            let to_ship = matrix.inverse();
            let up = axes::to_sim(to_ship.transform_vector3(Vec3::Y).normalize_or(Vec3::Y));
            let rise = matrix.w_axis.y as f64;
            let mut waders = waders(then, now, alpha, piece);
            let (mut landings, mut heads, mut pours) = (Vec::new(), Vec::new(), Vec::new());
            if let Some(told) = &self.told {
                pours = told.pours(&self.cells[index]);
                heads.clone_from(&told.heads);
                let cells = &self.cells[index];
                for (level, &cell) in levels.iter_mut().zip(cells) {
                    let says = told.stands.iter().rfind(|stands| stands.holds(cell));
                    *level = says.map_or(*level, |stands| up.dot(stands.face) + rise);
                }
                waders.extend(&told.waders);
                landings = told.landings(cells);
            }
            job.pieces.push(PieceJob {
                index,
                levels,
                up,
                rise,
                then: piece_then,
                now: piece_now,
                alpha,
                seen: axes::to_sim(to_ship.transform_point3(eye)),
                waders,
                landings,
                heads,
                pours,
            });
            self.drawn.push((index, matrix));
        }

        let framed = self.framed;
        let builder = self.builder.as_mut();
        let (sent, came) =
            builder.map_or_else(Default::default, |builder| builder.give(job, framed));
        // The pours are aged from the seconds sent.
        if sent {
            self.poured_at = Some(seconds);
        }
        for done in came {
            for (index, meshes) in done.meshes {
                if let Some(slot) = self.meshes.get_mut(index) {
                    *slot = meshes;
                }
            }
            self.pocket_in = done.pocket;
            self.flooding = done.flooding;
            self.made += 1;
        }
        self.throw_spray(seconds + self.ran_on, eye);
        self.pocket = self.pocket_in.and_then(|(piece, at, reach)| {
            let matrix = matrices.get(piece)?;
            Some((matrix.transform_point3(axes::point(at)), reach as f32))
        });
    }

    fn throw_spray(&mut self, seconds: f64, eye: Vec3) {
        let Some((pours, floods)) = &mut self.spray else {
            return;
        };
        let step = seconds - self.sprayed_at;
        self.sprayed_at = seconds;
        if !(0.0..=1.0).contains(&step) {
            pours.clear();
            floods.clear();
            return;
        }
        let feet: Vec<Foot> = self
            .drawn
            .iter()
            .flat_map(|&(index, matrix)| self.meshes[index].feet.iter().map(move |f| f.to(matrix)))
            .collect();
        let bursts: Vec<Burst> = self
            .drawn
            .iter()
            .flat_map(|&(k, matrix)| self.meshes[k].bursts.iter().map(move |b| b.to(matrix)))
            .collect();
        let aged = step.min(MOST_POURED) as f32;
        pours.step(&feet, eye, aged);
        floods.step(&bursts, eye, aged);
        for &(index, matrix) in &self.drawn {
            let streams = self.meshes[index].streams.iter();
            let streams: Vec<Stream> = streams.map(|stream| stream.to(matrix)).collect();
            pours.shed(&streams, eye, aged);
            for look in &self.room_bursts[index] {
                let now = (seconds - step..seconds).contains(&look.bursts);
                // Past its match's end no room of hers bursts.
                if now && self.ran_on == 0.0 {
                    pours.blast(&look.blast().to(matrix), eye);
                }
            }
        }
    }

    pub fn sprites(&self, out: &mut Vec<drawing::sprites::Sprite>) {
        if let Some((pours, floods)) = &self.spray {
            pours.sprites(out);
            floods.sprites(out);
        }
    }

    /// Metres of water drawn over a point of a piece's ship space; `None` off the field.
    pub fn over(&self, piece: i32, at: Vec3) -> Option<f32> {
        self.meshes.get(piece.max(0) as usize)?.soundings.over(at)
    }

    /// The light cast up into the eye's pocket (InnerPours).
    pub fn pocket_light(&self) -> Option<LocalLight> {
        let (position, range) = self.pocket?;
        Some(LocalLight {
            id: crate::her_lights::ids::pocket(),
            kind: LightKind::Point,
            position,
            direction: Vec3::NEG_Y,
            color: Vec3::from(inner_pours::POCKET_COLOUR),
            intensity: lumens_to_candela(inner_pours::POCKET_LUMENS),
            range,
            radius: 0.5,
            shadow: None,
            layers: LAYER_INSIDE,
            bounces: true,
        })
    }
}

/// Metres; a body's legs.
pub const WADER_RADIUS: f64 = 0.4;
pub const WADER_HEIGHT: f64 = 1.8;

/// The seats on a piece as they move between two ticks.
fn waders(then: &Seen, now: &Seen, alpha: f64, piece: i32) -> Vec<Wader> {
    let seconds = (now.tick - then.tick).max(1) as f64 * Ticks::SECONDS_PER_TICK;
    then.seats
        .iter()
        .zip(&now.seats)
        .filter(|(was, is)| was.piece == piece && is.piece == piece)
        .filter(|(_, is)| is.body != sim::player_state::PlayerBody::Out)
        .map(|(was, is)| Wader {
            feet: was.feet + (is.feet - was.feet) * alpha,
            vel: (is.feet - was.feet) * (1.0 / seconds),
            radius: WADER_RADIUS,
            height: WADER_HEIGHT,
        })
        .collect()
}

fn currents(of: &WaterOf) -> Currents {
    Currents::new(
        Some(Arc::clone(&of.rules)),
        Arc::clone(of.layout.structure.as_ref().expect("a structure")),
        Some(of.currents_more.clone()),
        of.gravity,
    )
}

/// Her water near the eye, run over her decks (ADR 0159).
pub fn flood_field(of: &WaterOf) -> FloodField {
    let structure = of.layout.structure.as_ref().expect("a structure");
    FloodField::new(
        &of.layout,
        Arc::clone(structure),
        Some(&of.shell),
        currents(of),
    )
}

fn piece_water(of: &WaterOf) -> PieceWater {
    let structure = Arc::clone(of.layout.structure.as_ref().expect("a structure"));
    PieceWater {
        flood: None,
        mesher: FloodMesher::default(),
        water: InnerWater::new(Arc::clone(&structure), Some(Arc::clone(&of.shell)))
            .with_flow(WaterFlow::new(Some(currents(of)))),
        pours: InnerPours::new(
            PourPlan::new(
                Arc::clone(&structure),
                &of.passages,
                &of.failing,
                Some(&of.layout),
            ),
            Some(PocketPlan::new(
                structure,
                of.passages.clone(),
                of.failing.clone(),
            )),
        ),
        bursts: of.bursts.clone(),
    }
}

/// A mesh per paint holding only the corners it uses, renumbered; `out` is reused.
pub fn split(vertices: &[Vertex], parts: &[Vec<u32>], out: &mut Vec<MeshData>) {
    out.resize_with(parts.len(), MeshData::default);
    let mut renumbered = vec![u32::MAX; vertices.len()];
    for (part, mesh) in parts.iter().zip(out.iter_mut()) {
        mesh.vertices.clear();
        mesh.indices.clear();
        renumbered.fill(u32::MAX);
        for &corner in part {
            let slot = &mut renumbered[corner as usize];
            if *slot == u32::MAX {
                *slot = mesh.vertices.len() as u32;
                mesh.vertices.push(vertices[corner as usize]);
            }
            mesh.indices.push(*slot);
        }
    }
}

/// A fall bent out by its throw times sqrt of its depth; each corner carries the flow (ADR 0055).
pub fn pour_meshes(placed: &[Placed], out: &mut Vec<MeshData>) {
    out.resize_with(POURS, MeshData::default);
    for mesh in out.iter_mut() {
        mesh.vertices.clear();
        mesh.indices.clear();
    }
    let (fall_corners, fall_uv, fall_triangles) = inner_pours::fall();
    let (patch_corners, patch_uv, patch_triangles) = inner_pours::froth();
    for sheet in placed {
        let kind = match sheet.shape {
            Shape::Fall => FALL,
            Shape::Patch => FROTH,
        } + if sheet.outdoor { OUTDOOR } else { 0 };
        let mesh = &mut out[kind];
        let right = axes::point(sheet.right);
        let up = axes::point(sheet.up);
        let forward = axes::point(sheet.forward);
        let size = axes::point(sheet.size);
        let at = axes::point(sheet.at);
        let thrown = axes::point(sheet.thrown);
        let (corners, uvs, triangles, facing) = match sheet.shape {
            Shape::Fall => (&fall_corners, &fall_uv, &fall_triangles, -forward),
            Shape::Patch => (&patch_corners, &patch_uv, &patch_triangles, up),
        };
        let sides: &[f32] = if sheet.shape == Shape::Fall {
            &[1.0, -1.0]
        } else {
            &[1.0]
        };
        // Cut to its room: a pocket's bubbles lie on the water of the cell over it, no further.
        let room = (sheet.room.size.x < ROOMLESS).then(|| {
            let low = axes::point(sheet.room.position) - Vec3::splat(ROOM_SLACK);
            let high = axes::point(sheet.room.end()) + Vec3::splat(ROOM_SLACK);
            (low, high)
        });
        for &side in sides {
            let made: Vec<Vertex> = corners
                .iter()
                .zip(uvs.iter())
                .map(|(corner, uv)| {
                    let mut local = Vec3::from(*corner);
                    if sheet.shape == Shape::Fall {
                        local += thrown * uv[1].clamp(0.0, 1.0).sqrt();
                    }
                    let point = at
                        + right * (local.x * size.x)
                        + up * (local.y * size.y)
                        + forward * (local.z * size.z);
                    let flow = match sheet.shape {
                        Shape::Fall => fall_flow(uv[1], right, up, forward, size, thrown),
                        Shape::Patch => froth_flow(local, right, forward, size, sheet.strength),
                    };
                    Vertex {
                        pos: point.into(),
                        normal: (facing * side).into(),
                        tangent: flow.into(),
                        uv: *uv,
                        uv1: [0, 0],
                    }
                })
                .collect();
            let turned = triangles.as_chunks::<3>().0.iter().map(|triangle| {
                if side > 0.0 {
                    [triangle[0], triangle[1], triangle[2]]
                } else {
                    [triangle[0], triangle[2], triangle[1]]
                }
            });
            match room {
                Some((low, high)) if !made.iter().all(|v| within(v, low, high)) => {
                    for triangle in turned {
                        let corners = triangle.map(|i| made[i as usize]);
                        let kept = clipped(&corners, low, high);
                        fanned(kept, mesh);
                    }
                }
                _ => {
                    let first = mesh.vertices.len() as u32;
                    mesh.vertices.extend(made);
                    for triangle in turned {
                        mesh.indices.extend(triangle.map(|i| first + i));
                    }
                }
            }
        }
    }
}

/// A cut triangle's corners as a fan from the first.
fn fanned(kept: Vec<Vertex>, mesh: &mut MeshData) {
    let first = mesh.vertices.len() as u32;
    for fan in 1..kept.len().saturating_sub(1) as u32 {
        mesh.indices
            .extend_from_slice(&[first, first + fan, first + fan + 1]);
    }
    mesh.vertices.extend(kept);
}

/// Brought up to date if `fresh`; whether there is anything of it to draw.
fn is_shown(r: &mut Renderer, mesh: MeshHandle, data: &MeshData, fresh: bool) -> bool {
    if fresh {
        r.update_mesh(mesh, data);
    }
    !data.indices.is_empty()
}

/// A body of water thrown through a side stove in, cut to its room.
fn body_mesh(body: &Body, mesh: &mut MeshData) {
    let (corners, triangles) = body.mesh();
    let low = axes::point(body.room.position) - Vec3::splat(ROOM_SLACK);
    let high = axes::point(body.room.end()) + Vec3::splat(ROOM_SLACK);
    let corners: Vec<Vertex> = corners
        .iter()
        .map(|corner| Vertex {
            pos: corner.pos.into(),
            normal: corner.normal.into(),
            tangent: corner.flow.into(),
            uv: corner.uv.into(),
            uv1: [corner.thrown / FLUNG_MOST, corner.round]
                .map(|share| (share.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16),
        })
        .collect();
    for triangle in triangles.as_chunks::<3>().0 {
        let kept = clipped(&triangle.map(|i| corners[i as usize]), low, high);
        fanned(kept, mesh);
    }
}

/// m/s of a corner's `uv1` at its most, as `clear.wgsl`'s.
const FLUNG_MOST: f32 = 40.0;
/// A room wider than this is everywhere (`pour_plan::ANYWHERE`).
const ROOMLESS: f64 = 1e8;
/// Metres: froth lies a hair over its water.
const ROOM_SLACK: f32 = 0.02;

fn within(v: &Vertex, low: Vec3, high: Vec3) -> bool {
    let p = Vec3::from(v.pos);
    p.cmpge(low).all() && p.cmple(high).all()
}

/// What is left inside the box, in order round it; new corners' flow and uv read between.
fn clipped(triangle: &[Vertex; 3], low: Vec3, high: Vec3) -> Vec<Vertex> {
    let mut kept = triangle.to_vec();
    for axis in 0..3 {
        for (bound, sign) in [(low[axis], 1.0f32), (high[axis], -1.0)] {
            let inside = |v: &Vertex| (v.pos[axis] - bound) * sign;
            let mut next = Vec::with_capacity(kept.len() + 1);
            for (at, corner) in kept.iter().enumerate() {
                let after = &kept[(at + 1) % kept.len()];
                let (here, there) = (inside(corner), inside(after));
                if here >= 0.0 {
                    next.push(*corner);
                }
                if (here >= 0.0) != (there >= 0.0) {
                    next.push(between(corner, after, here / (here - there)));
                }
            }
            kept = next;
            if kept.is_empty() {
                return kept;
            }
        }
    }
    kept
}

fn between(from: &Vertex, to: &Vertex, share: f32) -> Vertex {
    Vertex {
        pos: Vec3::from(from.pos).lerp(Vec3::from(to.pos), share).into(),
        normal: from.normal,
        tangent: glam::Vec4::from(from.tangent)
            .lerp(glam::Vec4::from(to.tangent), share)
            .into(),
        uv: glam::Vec2::from(from.uv)
            .lerp(glam::Vec2::from(to.uv), share)
            .into(),
        uv1: from.uv1,
    }
}

struct PieceMeshes {
    sheets: Vec<MeshHandle>,
    pours: Vec<MeshHandle>,
    floods: Vec<MeshHandle>,
}

/// Per piece, meshes made empty at its first frame and rewritten after each build.
pub struct WaterGpu {
    sheets: [MaterialHandle; inner_water::PAINTS],
    floods: [MaterialHandle; FLOODS],
    pours: [MaterialHandle; 2],
    meshes: Vec<Option<PieceMeshes>>,
    /// `SinkingWater::made` as last rewritten.
    uploaded: u64,
    wet: WetMap,
    ripples: RippleMap,
}

impl WaterGpu {
    pub fn new(r: &mut Renderer) -> Self {
        let sheets = [
            r.add_material(&sheet_look()),
            r.add_material(&sheet_look()),
            r.add_material(&froth_look(false)),
            r.add_material(&pocketed(sheet_look())),
            r.add_material(&fouled(sheet_look())),
            r.add_material(&shipped(sheet_look())),
            r.add_material(&froth_look(false)),
        ];
        let pours = [
            r.add_material(&fall_look()),
            r.add_material(&froth_look(true)),
        ];
        let looks = [
            flood_look(),
            pocketed(flood_look()),
            fouled(flood_look()),
            shipped(flood_look()),
        ];
        let floods = looks.map(|look| r.add_material(&look));
        WaterGpu {
            sheets,
            floods,
            pours,
            meshes: Vec::new(),
            uploaded: 0,
            wet: WetMap::default(),
            ripples: RippleMap::default(),
        }
    }

    pub fn draw(&mut self, r: &mut Renderer, water: &SinkingWater, out: &mut Vec<DrawItem>) {
        if self.meshes.len() < water.meshes.len() {
            self.meshes.resize_with(water.meshes.len(), || None);
        }
        let built = water.made != self.uploaded;
        self.uploaded = water.made;
        self.wet_by(r, water, built);
        for &(piece, matrix) in &water.drawn {
            let made = &water.meshes[piece];
            let fresh = built || self.meshes[piece].is_none();
            let PieceMeshes {
                sheets,
                pours,
                floods,
            } = self.meshes[piece].get_or_insert_with(|| {
                let empty = MeshData::default();
                let mut made = |count| (0..count).map(|_| r.add_mesh(&empty)).collect();
                PieceMeshes {
                    sheets: made(inner_water::PAINTS),
                    pours: made(POURS),
                    floods: made(FLOODS),
                }
            });
            for (look, (&mesh, data)) in floods.iter().zip(&made.flood).enumerate() {
                if is_shown(r, mesh, data, fresh) {
                    let item = DrawItem::new(mesh, self.floods[look], matrix);
                    out.push(item.with_layers(water_layers(look == OPEN_FLOOD)));
                }
            }
            for (paint, (&mesh, data)) in sheets.iter().zip(&made.sheets).enumerate() {
                if is_shown(r, mesh, data, fresh) {
                    let open =
                        matches!(paint, inner_water::OPEN_PAINT | inner_water::OPEN_LIP_PAINT);
                    let item = DrawItem::new(mesh, self.sheets[paint], matrix);
                    out.push(item.with_layers(water_layers(open)));
                }
            }
            for (kind, (&mesh, data)) in pours.iter().zip(&made.pours).enumerate() {
                if is_shown(r, mesh, data, fresh) {
                    let pour = DrawItem::new(mesh, self.pours[kind % OUTDOOR], matrix);
                    out.push(pour.with_layers(crate::draw_layers::layers(kind < OUTDOOR)));
                }
            }
        }
    }

    /// The piece the eye is in wets what is drawn; the others' water is out of its sight.
    fn wet_by(&mut self, r: &mut Renderer, water: &SinkingWater, built: bool) {
        let near = water
            .drawn
            .iter()
            .find(|(piece, _)| !water.meshes[*piece].wet.decks.is_empty());
        let Some(&(piece, matrix)) = near else {
            r.set_wet_map(None, false);
            r.set_ripples(None, false);
            return;
        };
        if built {
            self.wet = wet_map(&water.meshes[piece].wet);
            self.ripples = ripple_map(piece, &water.meshes[piece].ripples);
        }
        self.wet.to_local = matrix.inverse();
        self.ripples.to_local = self.wet.to_local;
        r.set_wet_map(Some(&self.wet), built);
        r.set_ripples(Some(&self.ripples), built);
    }

    pub fn free(&mut self, r: &mut Renderer) {
        r.set_wet_map(None, false);
        r.set_ripples(None, false);
        for of in self.meshes.drain(..).flatten() {
            for mesh in of.sheets.into_iter().chain(of.pours).chain(of.floods) {
                r.remove_mesh(mesh);
            }
        }
        for material in self.sheets.into_iter().chain(self.pours).chain(self.floods) {
            r.remove_material(material);
        }
    }
}

const _: () = assert!(
    flood_mesh::WET_WIDE == shoal_render::WET_WIDE
        && flood_mesh::WET_HIGH == shoal_render::WET_HIGH
        && flood_ripples::COLUMNS == shoal_render::RIPPLE_COLUMNS
        && flood_ripples::DECKS_MOST == shoal_render::RIPPLE_DECKS
);

fn ripple_map(piece: usize, decks: &[flood_ripples::RippleDeck]) -> RippleMap {
    let packed = |column: &Option<flood_ripples::RippleColumn>| {
        column.as_ref().map_or(RIPPLE_WALL, |c| {
            ripple_column(c.flow, c.depth, c.stir, c.foam, c.insets)
        })
    };
    RippleMap {
        to_local: Mat4::IDENTITY,
        column: drawing::flood_plan::GRID as f32,
        decks: decks
            .iter()
            .map(|deck| RippleDeck {
                key: (piece as u64) << 32 | deck.level as u64,
                low: deck.corner(),
                floor: deck.floor,
                top: deck.top,
                columns: deck.columns.iter().map(packed).collect(),
            })
            .collect(),
    }
}

fn wet_map(wet: &WetDecks) -> WetMap {
    let texel = drawing::flood_plan::GRID as f32;
    WetMap {
        to_local: Mat4::IDENTITY,
        texel,
        under: flood_mesh::MARK_UNDER,
        range: flood_mesh::MARK_RANGE,
        layers: wet
            .decks
            .iter()
            .map(|deck| WetLayer {
                low: Vec2::new(deck.low[0] as f32, deck.low[1] as f32) * texel,
                floor: deck.floor,
                top: deck.top,
            })
            .collect(),
        texels: wet.columns.clone(),
    }
}

#[cfg(test)]
mod room_tests {
    use super::*;

    fn corner(x: f32, z: f32) -> Vertex {
        Vertex {
            pos: [x, 0.0, z],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, x],
            uv: [x, z],
            uv1: [0, 0],
        }
    }

    #[test]
    fn a_pour_is_cut_to_its_room() {
        let (low, high) = (Vec3::new(0.0, -1.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
        let triangle = [corner(0.5, 0.5), corner(2.5, 0.5), corner(0.5, 0.9)];
        let kept = clipped(&triangle, low, high);
        assert_eq!(kept.len(), 4, "its far corner cut off square");
        assert!(kept.iter().all(|v| within(v, low, high)));
        let cut = kept
            .iter()
            .filter(|v| (v.pos[0] - 1.0).abs() < 1e-6)
            .collect::<Vec<_>>();
        assert_eq!(cut.len(), 2);
        for v in cut {
            assert!((v.tangent[3] - 1.0).abs() < 1e-6, "its flow read between");
            assert!((v.uv[0] - 1.0).abs() < 1e-6, "its uv read between");
        }
        let outside = [corner(2.0, 0.5), corner(3.0, 0.5), corner(2.0, 0.9)];
        assert!(clipped(&outside, low, high).is_empty());
    }
}
