//! Her body by pieces and her collapsing decks apart, worked out off the window thread.

use super::plan::SinkingPlan;
use drawing::bodywork::{Bodywork, Spread};
use drawing::deck_wreck::DeckWreck;
use drawing::ship_drawing::{self, BodyFrame, BodyScope};
use drawing::{axes, funnel_dressing, MeshBuilder, ShipPaint};
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use std::sync::Arc;

pub struct PieceBody {
    pub piece: i32,
    /// The tests read it; what is drawn is `chunked`.
    pub built: MeshBuilder,
    pub chunked: crate::body::Chunked,
}

/// In her ship space; the torn ends hang on her, the rest on the deck's node.
pub struct DeckMeshes {
    pub rim: MeshBuilder,
    pub shards: Vec<MeshBuilder>,
    pub loose: Option<MeshBuilder>,
    pub torn: Option<MeshBuilder>,
}

/// In her ship space (StructureView's): the casing stays on her, the funnel over it falls.
pub struct FunnelMeshes {
    pub casing: Option<MeshBuilder>,
    pub standing: MeshBuilder,
}

/// StructureView's FunnelSides.
pub const FUNNEL_SIDES: usize = 32;

pub struct Bodies {
    pub pieces: Vec<PieceBody>,
    pub decks: Vec<DeckMeshes>,
    pub funnels: Vec<FunnelMeshes>,
}

impl Bodies {
    /// With `making`, the levels of detail too, so the upload is the upload alone (ADR 0085).
    pub fn of(
        plan: &SinkingPlan,
        torn: bool,
        spread: Spread,
        making: Option<shoal_render::LodMaking>,
    ) -> Bodies {
        let mut frame = None;
        // Each piece leaves to the kit what the whole of her does: fittings sink with their piece.
        let says = crate::body::says();
        let pieces = plan
            .layouts
            .iter()
            .enumerate()
            .map(|(piece, layout)| {
                let work = Bodywork::of(
                    layout,
                    BodyScope {
                        apart: Some(&plan.apart[piece]),
                        stairs: says.stairs,
                        boats: says.boats,
                        vents: says.vents,
                        furnished: says.furnished(layout).as_ref(),
                    },
                    None,
                    spread,
                );
                if piece == 0 {
                    frame = work.frame.clone();
                }
                let mut built = work.builder();
                for cut in plan.cuts[piece].iter().filter(|_| torn) {
                    cut.tear(&mut built);
                }
                PieceBody {
                    piece: piece as i32,
                    chunked: match making {
                        Some(making) => crate::body::chunked_with_levels(&built, making, spread),
                        None => crate::body::chunked(&built),
                    },
                    built,
                }
            })
            .collect();

        let layout = &plan.layouts[0];
        let part = |draw: &dyn Fn(&mut MeshBuilder)| {
            let mut mesh = MeshBuilder::new(ship_drawing::PAINTS);
            ship_drawing::inside(layout, &mut mesh, frame.as_deref());
            draw(&mut mesh);
            bare(mesh)
        };
        let decks = plan
            .decks
            .iter()
            .map(|deck| {
                let wreck = DeckWreck::new(&deck.platform);
                DeckMeshes {
                    rim: part(&|mesh| wreck.draw_rim(mesh)),
                    shards: (0..wreck.outlines.len())
                        .map(|index| part(&|mesh| wreck.draw_shard(mesh, index)))
                        .collect(),
                    loose: wreck.breaks.then(|| part(&|mesh| wreck.draw_loose(mesh))),
                    torn: wreck.breaks.then(|| part(&|mesh| wreck.draw_torn(mesh))),
                }
            })
            .collect();
        let funnels = plan
            .funnels
            .iter()
            .map(|funnel| {
                let blocker = &layout.blockers[funnel.blocker];
                funnel_meshes(layout, frame.as_deref(), blocker, funnel.foot)
            })
            .collect();
        Bodies {
            pieces,
            decks,
            funnels,
        }
    }
}

/// The casing is sorted with the room round it by `frame`; none: in the open air.
pub fn funnel_meshes(
    layout: &Arc<ShipLayout>,
    frame: Option<&BodyFrame>,
    blocker: &ShipBlocker,
    foot: f64,
) -> FunnelMeshes {
    let radius = blocker.radius as f32;
    let at = |height: f32| axes::point_of(blocker.centre.x, height as f64, blocker.centre.y);
    let bottom = blocker.bottom as f32;
    let foot_at = foot as f32;
    let top = blocker.top as f32 - ship_drawing::BLOCKER_SHORT;
    let casing = (foot_at > bottom).then(|| {
        let mut mesh = MeshBuilder::new(ship_drawing::PAINTS);
        ship_drawing::inside(layout, &mut mesh, frame);
        let plate = ship_drawing::FUNNEL_CASING.index();
        let height = foot_at - bottom;
        mesh.cylinder_where_it_stands(plate, at(bottom), radius, height, FUNNEL_SIDES);
        bare(mesh)
    });
    let mut standing = MeshBuilder::new(ship_drawing::PAINTS);
    if let Some(funnel) = drawing::spars::funnel(layout, blocker) {
        funnel_dressing::raked(&mut standing, &funnel, foot);
    } else if top > foot_at {
        // Buff up to the black top her drawing gives a funnel.
        let band = foot_at.max(bottom + (top - bottom) * (1.0 - ship_drawing::FUNNEL_TOP));
        if band > foot_at {
            let funnel = ShipPaint::Funnel.index();
            standing.cylinder(
                funnel,
                at(foot_at),
                radius,
                band - foot_at,
                FUNNEL_SIDES,
                true,
            );
        }
        let black = ShipPaint::FunnelTop.index();
        standing.cylinder(black, at(band), radius, top - band, FUNNEL_SIDES, false);
        funnel_dressing::dress(&mut standing, blocker, foot, top);
    }
    FunnelMeshes { casing, standing }
}

/// As `Bodywork::builder`.
fn bare(mut mesh: MeshBuilder) -> MeshBuilder {
    mesh.clear_modes();
    mesh
}

/// Half the threads: the match and the bots run on the rest.
pub fn half_threads(count: usize, work: &(dyn Fn(usize) + Sync)) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let width = (std::thread::available_parallelism().map_or(2, |n| n.get()) / 2)
        .min(count)
        .max(1);
    let take = || loop {
        let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if at >= count {
            break;
        }
        work(at);
    };
    std::thread::scope(|scope| {
        for _ in 1..width {
            scope.spawn(take);
        }
        take();
    });
}
