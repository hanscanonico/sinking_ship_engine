//! What her sinking will draw, read once off her schedule (on the match thread, which alone
//! asks it): each piece of her as her drawing cuts it (Unity's `DrawingWork.Drawn`), what of
//! each is drawn apart from its body (`DrawnApart`), the decks that collapse and where they
//! land (`StructureView`'s decks), her furnaces' fires and the iceberg she strikes. Plain data
//! once made: the window thread reads it, never the schedule.

use drawing::deck_wreck;
use drawing::drawn_apart::DrawnApart;
use drawing::furnace_fires::Fire;
use drawing::iceberg::Iceberg;
use drawing::iceberg_planner::{self, Model};
use sim::match_config::MatchConfig;
use sim::pieces::Pieces;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::piece_structure::PieceStructure;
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
    /// Per piece, what of it is left out of its body: the decks that collapse. Her funnels
    /// stay in her body (their falls are not drawn yet).
    pub apart: Vec<DrawnApart>,
    /// The decks that collapse, in her layout's order.
    pub decks: Vec<DeckPlan>,
    /// Her furnaces' fires, ship space (`furnaces::fires`).
    pub fires: Vec<Fire>,
    /// The berg she strikes; none without a hit or the models.
    pub iceberg: Option<Arc<Iceberg>>,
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
        let apart = layouts
            .iter()
            .map(|part| {
                let mut apart = DrawnApart::of(part, Some(schedule));
                apart.blockers.clear();
                apart.funnels.clear();
                apart
            })
            .collect();
        let decks = DrawnApart::of(layout, Some(schedule))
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
        }
    }

    /// How many pieces of her there are, the whole ship first.
    pub fn pieces(&self) -> usize {
        self.layouts.len()
    }

    /// Whether her body must be drawn by pieces of her own (`bodies`): she parts, or a deck of
    /// hers collapses and is left out of it. Otherwise the body the client drew at load is hers.
    pub fn redraws_body(&self) -> bool {
        self.pieces() > 1 || !self.decks.is_empty()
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
