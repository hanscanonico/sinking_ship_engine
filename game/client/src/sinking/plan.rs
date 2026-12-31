//! What her sinking draws, read once off her schedule on the match thread, which alone asks it.

use drawing::burst_look::{self, BurstLook};
use drawing::deck_wreck;
use drawing::drawn_apart::DrawnApart;
use drawing::furnace_fires::Fire;
use drawing::hull_shape::HullShape;
use drawing::iceberg::Iceberg;
use drawing::iceberg_planner::{self, Model};
use drawing::inside::Indoors;
use drawing::side_spray::Waterline;
use drawing::torn_end::Cut;
use glam::{DQuat, DVec3};
use sim::air_vents::AirVents;
use sim::brawl_rules::BrawlRules;
use sim::funnel_fall::FunnelFall;
use sim::funnel_rest::FunnelRest;
use sim::match_config::MatchConfig;
use sim::pieces::Pieces;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::piece_structure::PieceStructure;
use sim::sinking::ship_fitting::ShipFitting;
use sim::sinking::ship_opening::ShipOpening;
use sim::vec2::Vec2;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

/// A deck the schedule collapses (StructureView's `Deck`), in her whole layout.
#[derive(Clone, Debug)]
pub struct DeckPlan {
    pub index: usize,
    pub platform: ShipPlatform,
    /// The height of the floor it lands on (`deck_wreck::floor_beneath`).
    pub floor: f64,
    pub at: i32,
    /// Along her: the piece it hangs under once she parts.
    pub middle: f64,
}

/// By name (`iceberg_planner::BERGS`, `GROWLERS`).
pub type Bergs = BTreeMap<String, Model>;

pub struct SinkingPlan {
    /// Per piece, the whole ship first: x from, x to.
    pub spans: Vec<Vec2>,
    /// Per piece, its ends that are cuts.
    pub cuts: Vec<Vec<Cut>>,
    pub layouts: Vec<Arc<ShipLayout>>,
    /// Per piece, the collapsing decks and falling funnels left out of its body.
    pub apart: Vec<DrawnApart>,
    pub decks: Vec<DeckPlan>,
    /// Ship space (`furnaces::fires`).
    pub fires: Vec<Fire>,
    /// None without a hit or the models.
    pub iceberg: Option<Arc<Iceberg>>,
    /// Per piece; none for a layout without a structure.
    pub waters: Vec<Option<WaterOf>>,
    pub funnels: Vec<FunnelPlan>,
    /// `crate::afloat`, ADR 0048.
    pub track: Track,
    /// Where her faces are sorted indoors, for what lies loose among them.
    pub indoors: Option<Indoors>,
    pub bursts: Vec<BurstLook>,
    /// Her whole side at the sea.
    pub waterline: Option<Waterline>,
}

/// Her place every TRACK_EVERY ticks to her end, read without the schedule (ADR 0048).
#[derive(Clone, Debug, Default)]
pub struct Track {
    pub every: i32,
    pub places: Vec<(DVec3, DQuat)>,
}

/// Half a second.
const TRACK_EVERY: i32 = 15;

impl Track {
    /// Each place as `placed_at` has it (the timeline alone), else her pose.
    pub fn of(schedule: &SinkSchedule) -> Track {
        let end = schedule.end_tick();
        if end < 0 {
            return Track::default();
        }
        let places = (0..=end / TRACK_EVERY + 1)
            .map(|k| {
                let tick = k * TRACK_EVERY;
                let pose = schedule
                    .placed_at(tick)
                    .unwrap_or_else(|| schedule.pose_at(tick));
                crate::view::parts(&pose.transform)
            })
            .collect();
        Track {
            every: TRACK_EVERY,
            places,
        }
    }

    /// Her place at a fractional tick, held at her track's ends.
    pub fn at(&self, tick: f64) -> Option<(DVec3, DQuat)> {
        let last = self.places.len().checked_sub(1)?;
        let s = (tick / self.every.max(1) as f64).clamp(0.0, last as f64);
        let i = (s.floor() as usize).min(last.saturating_sub(1));
        let j = (i + 1).min(last);
        let f = (s - i as f64).clamp(0.0, 1.0);
        let (a_at, a_turn) = self.places[i];
        let (b_at, b_turn) = self.places[j];
        Some((a_at.lerp(b_at, f), a_turn.slerp(b_turn, f)))
    }
}

/// A felled funnel (StructureView's `Funnel`): standing below `foot`, turned about it above.
#[derive(Clone, Debug)]
pub struct FunnelPlan {
    pub blocker: usize,
    pub fall: FunnelFall,
    /// `FunnelRest::breaks_at`, held to its blocker.
    pub foot: f64,
    /// Degrees (`FunnelRest::resting`).
    pub rest: f64,
}

/// What a piece's water, pours and pockets are drawn from (`Currents::of_piece`, ADR 0055).
#[derive(Clone)]
pub struct WaterOf {
    pub layout: Arc<ShipLayout>,
    pub shell: Arc<HullShape>,
    pub passages: Vec<ShipOpening>,
    pub failing: Vec<ShipOpening>,
    pub rules: Arc<BrawlRules>,
    pub currents_more: Vec<ShipOpening>,
    pub gravity: f64,
    /// Those on it.
    pub bursts: Vec<BurstLook>,
}

impl SinkingPlan {
    /// On the thread that asks the schedule.
    pub fn of(config: &MatchConfig, schedule: &SinkSchedule, bergs: Option<&Bergs>) -> Self {
        let layout = &config.ship;
        let count = schedule.piece_count().max(1);
        let ends = match &layout.structure {
            Some(structure) if count > 1 => PieceStructure::span_of(structure),
            _ => Vec2::ZERO,
        };
        let layouts = layouts_of(config, schedule, count, ends);
        let spans: Vec<Vec2> = (0..count)
            .map(|piece| {
                if count > 1 {
                    schedule.span_of(piece)
                } else {
                    Vec2::new(f64::NEG_INFINITY, f64::INFINITY)
                }
            })
            .collect();
        let cuts = cuts_of(&spans, ends, config.sea().tear as f32);
        // Felled funnels are drawn apart (StructureView); the rest stay in her body.
        let whole = DrawnApart::of(layout, Some(schedule));
        let funnels = funnels_of(layout, schedule, &whole);
        let apart = layouts
            .iter()
            .map(|part| apart_of(part, schedule, &funnels))
            .collect();
        let decks = decks_of(layout, &whole);
        let bursts = burst_look::looks(schedule, layout);
        let waters = waters_of(config, schedule, &layouts, &bursts);
        let iceberg = bergs.and_then(|bergs| {
            let model = |name: &str| bergs.get(name).cloned().unwrap_or_else(empty_model);
            Iceberg::make(schedule, layout, config.match_seed, &model).map(Arc::new)
        });
        SinkingPlan {
            cuts,
            spans,
            layouts,
            apart,
            decks,
            fires: drawing::furnaces::fires(layout),
            iceberg,
            waters,
            funnels,
            track: Track::of(schedule),
            indoors: Indoors::of(layout),
            bursts,
            waterline: Waterline::of(layout),
        }
    }

    pub fn pieces(&self) -> usize {
        self.layouts.len()
    }

    /// Otherwise the body the client drew at load is hers.
    pub fn redraws_body(&self) -> bool {
        self.pieces() > 1 || !self.decks.is_empty() || !self.funnels.is_empty()
    }

    /// Of the pieces standing, aft to fore, the last beginning at or aft of x (`fx_pieces::along`).
    pub fn along(&self, standing: &[i32], x: f64) -> i32 {
        for at in (1..standing.len()).rev() {
            let span = self.spans.get(standing[at] as usize);
            if span.is_some_and(|span| x >= span.x) {
                return standing[at];
            }
        }
        standing.first().copied().unwrap_or(0)
    }
}

fn layouts_of(
    config: &MatchConfig,
    schedule: &SinkSchedule,
    count: i32,
    ends: Vec2,
) -> Vec<Arc<ShipLayout>> {
    let layout = &config.ship;
    let tear = config.sea().tear;
    (0..count)
        .map(|piece| {
            if piece == 0 {
                Arc::clone(layout)
            } else {
                let structure = schedule.structure_of(piece);
                Pieces::cut(
                    layout,
                    Some(&structure),
                    schedule.span_of(piece),
                    ends,
                    tear,
                    &mut Vec::new(),
                    true,
                )
            }
        })
        .collect()
}

/// Per piece, those of its ends that are not her own.
fn cuts_of(spans: &[Vec2], ends: Vec2, tear: f32) -> Vec<Vec<Cut>> {
    (spans.iter())
        .map(|span| {
            let sides = [(span.x, -1.0), (span.y, 1.0)].into_iter();
            sides
                .filter(|&(at, _)| spans.len() > 1 && PieceStructure::cuts(at, ends))
                .map(|(at, toward)| Cut {
                    at: at as f32,
                    toward,
                    tear,
                })
                .collect()
        })
        .collect()
}

fn funnels_of(
    layout: &Arc<ShipLayout>,
    schedule: &SinkSchedule,
    whole: &DrawnApart,
) -> Vec<FunnelPlan> {
    let ending = schedule.pose_at(schedule.end_tick());
    whole
        .funnels
        .iter()
        .filter_map(|(&blocker, fitting)| {
            let fall = ending
                .falls
                .iter()
                .find(|fall| fall.fitting.name == fitting.name)?
                .clone();
            let standing = &layout.blockers[blocker];
            let foot = FunnelRest::breaks_at(layout, fitting)
                .clamp(standing.bottom, standing.top.max(standing.bottom));
            Some(FunnelPlan {
                blocker,
                rest: FunnelRest::resting(layout, &fall, foot),
                foot,
                fall,
            })
        })
        .collect()
}

/// Of its funnels, only those that will fall.
fn apart_of(part: &ShipLayout, schedule: &SinkSchedule, funnels: &[FunnelPlan]) -> DrawnApart {
    let felled = |fitting: &ShipFitting| {
        funnels
            .iter()
            .any(|funnel| funnel.fall.fitting.name == fitting.name)
    };

    let mut apart = DrawnApart::of(part, Some(schedule));
    apart.funnels.retain(|_, fitting| felled(fitting));
    let kept: Vec<usize> = apart.funnels.keys().copied().collect();
    apart.blockers.retain(|blocker| kept.contains(blocker));
    apart
}

fn decks_of(layout: &ShipLayout, whole: &DrawnApart) -> Vec<DeckPlan> {
    whole
        .collapses
        .iter()
        .map(|(&index, scheduled)| {
            let platform = layout.platforms[index].clone();
            DeckPlan {
                index,
                floor: deck_wreck::floor_beneath(layout, &platform),
                at: scheduled.at,
                middle: platform.area.get_center().x,
                platform,
            }
        })
        .collect()
}

fn waters_of(
    config: &MatchConfig,
    schedule: &SinkSchedule,
    layouts: &[Arc<ShipLayout>],
    bursts: &[BurstLook],
) -> Vec<Option<WaterOf>> {
    // What her currents pass besides her structure's openings, as the sim's (`of_piece`).
    let mut currents_more: Vec<ShipOpening> = Vec::new();
    if let Some(damage) = schedule.damage() {
        currents_more.extend(damage.openings.iter().cloned());
    }
    currents_more.extend(schedule.failing().iter().cloned());
    layouts
        .iter()
        .enumerate()
        .map(|(piece, layout)| {
            let structure = layout.structure.as_ref()?;
            let mut passages = schedule.passages();
            let mut failing = schedule.failing().to_vec();
            let mut on_it = bursts.to_vec();
            if piece != 0 {
                let span = schedule.span_of(piece as i32);
                on_it.retain(|burst| (span.x..=span.y).contains(&burst.x));
                passages = AirVents::kept(&passages, structure, span);
                failing = AirVents::kept(&failing, structure, span);
            }
            Some(WaterOf {
                layout: Arc::clone(layout),
                shell: Arc::new(HullShape::of(layout)),
                passages,
                failing,
                rules: Arc::clone(&config.rules),
                currents_more: currents_more.clone(),
                gravity: config.sea().gravity,
                bursts: on_it,
            })
        })
        .collect()
}

fn empty_model() -> Model {
    Model::new(Vec::new(), Vec::new())
}

/// Read once a process; none without `icebergs.glb`.
pub fn bergs() -> Option<Arc<Bergs>> {
    static BERGS: OnceLock<Option<Arc<Bergs>>> = OnceLock::new();
    let read = || read_bergs(&crate::kit::models_dir()).map(Arc::new);
    BERGS.get_or_init(read).clone()
}

/// Each model in its top node's frame, which the file leaves unmoved.
fn read_bergs(models: &Path) -> Option<Bergs> {
    let model = shoal_asset::load_gltf_meshes(models.join("icebergs.glb")).ok()?;
    let mut corners: BTreeMap<String, (Vec<sim::Vec3>, Vec<sim::Vec3>)> = BTreeMap::new();
    for part in &model.parts {
        let name = part.root_name.as_str();
        if !iceberg_planner::BERGS.contains(&name) && !iceberg_planner::GROWLERS.contains(&name) {
            continue;
        }
        let (points, normals) = corners.entry(name.to_owned()).or_default();
        let turn = part.transform.inverse().transpose();
        for &index in &part.mesh.indices {
            let v = part.mesh.vertices[index as usize];
            let p = part.transform.transform_point3(glam::Vec3::from(v.pos));
            let n = turn
                .transform_vector3(glam::Vec3::from(v.normal))
                .normalize_or(glam::Vec3::Y);
            points.push(drawing::axes::to_sim(p));
            normals.push(drawing::axes::to_sim(n));
        }
    }
    let bergs: Bergs = corners
        .into_iter()
        .map(|(name, (points, normals))| (name, Model::new(points, normals)))
        .collect();
    (!bergs.is_empty()).then_some(bergs)
}
