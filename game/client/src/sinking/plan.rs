//! What her sinking will draw, read once off her schedule (on the match thread, which alone
//! asks it): each piece of her as her drawing cuts it (Unity's `DrawingWork.Drawn`), what of
//! each is drawn apart from its body (`DrawnApart`), the decks that collapse and where they
//! land (`StructureView`'s decks), her furnaces' fires and the iceberg she strikes. Plain data
//! once made: the window thread reads it, never the schedule.

use drawing::deck_wreck;
use drawing::drawn_apart::DrawnApart;
use drawing::furnace_fires::Fire;
use drawing::hull_shape::HullShape;
use drawing::iceberg::Iceberg;
use drawing::iceberg_planner::{self, Model};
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
use std::sync::Arc;

/// A deck the schedule collapses (StructureView's `Deck`), in her whole layout.
#[derive(Clone, Debug)]
pub struct DeckPlan {
    #[cfg_attr(not(test), allow(dead_code))]
    /// Its number among her platforms, and the platform.
    pub index: usize,
    pub platform: ShipPlatform,
    /// The height of the floor it lands on (`deck_wreck::floor_beneath`).
    pub floor: f64,
    /// The tick it gives way.
    pub at: i32,
    /// Where its middle lies along her: the piece it hangs under once she parts.
    pub middle: f64,
}

/// The iceberg's models by name (`iceberg_planner::BERGS`, `GROWLERS`), read off
/// `assets/models/icebergs.glb`.
pub type Bergs = BTreeMap<String, Model>;

/// What her sinking draws, as her schedule has it.
pub struct SinkingPlan {
    /// The match's seed: the particles' stream is seeded from it.
    #[allow(dead_code)]
    pub seed: u64,
    /// Per piece of her, the whole ship first, its stretch along her (x from, x to).
    pub spans: Vec<Vec2>,
    /// Per piece, its layout as her drawing cuts it; the first hers.
    pub layouts: Vec<Arc<ShipLayout>>,
    /// Per piece, what of it is left out of its body: the decks that collapse and the funnels
    /// that fall (the funnels that never fall stay in her body).
    pub apart: Vec<DrawnApart>,
    /// The decks that collapse, in her layout's order.
    pub decks: Vec<DeckPlan>,
    /// Her furnaces' fires, ship space (`furnaces::fires`).
    pub fires: Vec<Fire>,
    /// The berg she strikes; none without a hit or the models.
    pub iceberg: Option<Arc<Iceberg>>,
    /// Per piece, what her water inside it is drawn from (`water`); none for a layout without
    /// a structure.
    pub waters: Vec<Option<WaterOf>>,
    /// Her funnels that fall, in her layout's order of blockers.
    pub funnels: Vec<FunnelPlan>,
    /// Where her whole ship stands, tick by tick (`crate::afloat`, ADR 0048).
    pub track: Track,
}

/// Her whole ship's place in the world every TRACK_EVERY ticks from the match's first tick to
/// her end (ADR 0048): how she moves through the water and where the sea has stood on her, read
/// on the window thread without the schedule. Empty for a ship whose schedule has no end.
#[derive(Clone, Debug, Default)]
pub struct Track {
    pub every: i32,
    pub places: Vec<(DVec3, DQuat)>,
}

/// Ticks between two places of her track: half a second.
pub const TRACK_EVERY: i32 = 15;

impl Track {
    /// Off her schedule: each place as `placed_at` has it (the timeline alone), else her pose.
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

    /// Her place at a fractional tick, between the two about it (held at her track's ends);
    /// none for an empty track.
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

/// A funnel of hers the schedule fells (StructureView's `Funnel`): drawn apart from her body,
/// its casing below where it breaks off standing, the rest turned about its rim there as its
/// fall has it (`scene::funnel_turned`).
#[derive(Clone, Debug)]
pub struct FunnelPlan {
    /// Its blocker in her layout.
    pub blocker: usize,
    pub fall: FunnelFall,
    /// How high it breaks off (`FunnelRest::breaks_at`, held to its blocker), and how far over
    /// it comes to rest, in degrees (`FunnelRest::resting`).
    pub foot: f64,
    pub rest: f64,
}

/// What a piece's water, pours and pockets are drawn from (Unity's `MatchView` making
/// `InnerWater`, `PourPlan` and `PocketPlan` per piece): its layout, its shell as drawn, and the
/// openings water and air pass through — her whole ship every one, a piece those it keeps
/// (`AirVents::kept`). And what its currents are made of (`Currents::of_piece`, ADR 0055): the
/// rules, the openings besides its structure's (her damage's and what fails), gravity.
pub struct WaterOf {
    pub layout: Arc<ShipLayout>,
    pub shell: Arc<HullShape>,
    pub passages: Vec<ShipOpening>,
    pub failing: Vec<ShipOpening>,
    pub rules: Arc<BrawlRules>,
    pub currents_more: Vec<ShipOpening>,
    pub gravity: f64,
}

impl SinkingPlan {
    /// Her plan, from her config and her schedule: on the thread that asks the schedule.
    pub fn of(config: &MatchConfig, schedule: &SinkSchedule, bergs: Option<&Bergs>) -> Self {
        let layout = &config.ship;
        let count = schedule.piece_count().max(1);
        let ends = match &layout.structure {
            Some(structure) if count > 1 => PieceStructure::span_of(structure),
            _ => Vec2::ZERO,
        };
        let tear = config.sea().tear;
        let layouts: Vec<Arc<ShipLayout>> = (0..count)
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
            .collect();
        let spans = (0..count)
            .map(|piece| {
                if count > 1 {
                    schedule.span_of(piece)
                } else {
                    Vec2::new(f64::NEG_INFINITY, f64::INFINITY)
                }
            })
            .collect();
        // Her funnels the schedule fells are drawn apart (StructureView); the rest stay in
        // her body.
        let whole = DrawnApart::of(layout, Some(schedule));
        let ending = schedule.pose_at(schedule.end_tick());
        let funnels: Vec<FunnelPlan> = whole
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
            .collect();
        let felled = |fitting: &ShipFitting| {
            funnels
                .iter()
                .any(|funnel| funnel.fall.fitting.name == fitting.name)
        };
        let apart = layouts
            .iter()
            .map(|part| {
                let mut apart = DrawnApart::of(part, Some(schedule));
                apart.funnels.retain(|_, fitting| felled(fitting));
                let kept: Vec<usize> = apart.funnels.keys().copied().collect();
                apart.blockers.retain(|blocker| kept.contains(blocker));
                apart
            })
            .collect();
        let decks = whole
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
            .collect();
        // What her currents pass besides her structure's openings, as the sim's (`of_piece`).
        let mut currents_more: Vec<ShipOpening> = Vec::new();
        if let Some(damage) = schedule.damage() {
            currents_more.extend(damage.openings.iter().cloned());
        }
        currents_more.extend(schedule.failing().iter().cloned());
        let waters = layouts
            .iter()
            .enumerate()
            .map(|(piece, layout)| {
                let structure = layout.structure.as_ref()?;
                let mut passages = schedule.passages();
                let mut failing = schedule.failing().to_vec();
                if piece != 0 {
                    let span = schedule.span_of(piece as i32);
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
                })
            })
            .collect();
        let iceberg = bergs.and_then(|bergs| {
            let model = |name: &str| bergs.get(name).cloned().unwrap_or_else(empty_model);
            Iceberg::make(schedule, layout, config.match_seed, &model).map(Arc::new)
        });
        SinkingPlan {
            seed: config.match_seed as u64,
            spans,
            layouts,
            apart,
            decks,
            fires: drawing::furnaces::fires(layout),
            iceberg,
            waters,
            funnels,
            track: Track::of(schedule),
        }
    }

    /// How many pieces of her there are, the whole ship first.
    pub fn pieces(&self) -> usize {
        self.layouts.len()
    }

    /// Whether her body must be drawn by pieces of her own (`bodies`): she parts, or a deck of
    /// hers collapses and is left out of it. Otherwise the body the client drew at load is hers.
    pub fn redraws_body(&self) -> bool {
        self.pieces() > 1 || !self.decks.is_empty() || !self.funnels.is_empty()
    }

    /// Of the pieces standing, aft to fore, the one an x along her lies on (`fx_pieces::along`
    /// over the spans kept here): the last that begins at or aft of it.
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

fn empty_model() -> Model {
    Model::new(Vec::new(), Vec::new())
}

/// The bergs and growlers of `assets/models/icebergs.glb`, each its triangles' corners and
/// normals in its own frame (the top node's, which the file leaves unmoved); none where the
/// file will not read.
pub fn read_bergs(models: &Path) -> Option<Bergs> {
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
            points.push(sim::Vec3::new(p.x as f64, p.y as f64, p.z as f64));
            normals.push(sim::Vec3::new(n.x as f64, n.y as f64, n.z as f64));
        }
    }
    let bergs: Bergs = corners
        .into_iter()
        .map(|(name, (points, normals))| (name, Model::new(points, normals)))
        .collect();
    (!bergs.is_empty()).then_some(bergs)
}
