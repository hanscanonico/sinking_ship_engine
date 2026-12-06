//! Her body piece by piece (Unity's `DrawingWork`: each piece's body worked out on workers,
//! the whole of her first, then each piece she parts into, `Pieces.Drawn`), each without the
//! decks that collapse (`DrawnApart`); and those decks drawn apart to break up as they land
//! (`DeckWreck`: a rim, its shards, its loose planks and the torn ends left on the walls),
//! sorted into her indoor faces as her body is (`ship_drawing::inside`). Pure arithmetic over
//! her plan: worked out off the window thread, uploaded on it (`gpu`).

use super::plan::SinkingPlan;
use drawing::bodywork::{Bodywork, Spread};
use drawing::deck_wreck::DeckWreck;
use drawing::{axes, funnel_dressing, ship_drawing, MeshBuilder, ShipPaint};
use sim::ship_blocker::ShipBlocker;
use std::collections::HashSet;

/// One piece of her body: its number and its faces (an indoor builder in it).
pub struct PieceBody {
    pub piece: i32,
    /// Its faces as built (the tests read them; what is drawn is `chunked`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub built: MeshBuilder,
    /// Its faces cut into the stretches they are uploaded in, here off the window thread.
    pub chunked: crate::body::Chunked,
}

/// A collapsing deck's meshes, in her ship space: the deck's node holds the rim, the shards
/// and the loose planks; the torn ends hang on her.
pub struct DeckMeshes {
    pub rim: MeshBuilder,
    pub shards: Vec<MeshBuilder>,
    pub loose: Option<MeshBuilder>,
    pub torn: Option<MeshBuilder>,
}

/// A falling funnel's meshes, in her ship space (StructureView's): its casing below where it
/// breaks off, standing on her; and the funnel over that, buff and black and dressed
/// (`FunnelDressing`), which turns as it falls.
pub struct FunnelMeshes {
    pub casing: Option<MeshBuilder>,
    pub standing: MeshBuilder,
}

/// How many sides a falling funnel is drawn with (StructureView's FunnelSides).
pub const FUNNEL_SIDES: usize = 32;

/// Every piece of her body and every deck and funnel drawn apart.
pub struct Bodies {
    pub pieces: Vec<PieceBody>,
    pub decks: Vec<DeckMeshes>,
    pub funnels: Vec<FunnelMeshes>,
}

impl Bodies {
    /// Her plan's bodies, each piece's runs shared out by the spreader.
    pub fn of(plan: &SinkingPlan, spread: Spread) -> Bodies {
        let mut frame = None;
        let pieces = plan
            .layouts
            .iter()
            .enumerate()
            .map(|(piece, layout)| {
                let furnished: HashSet<usize> = drawing::furniture_fittings::furnished(layout)
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, furnished)| furnished.then_some(index))
                    .collect();
                let work = Bodywork::of(
                    layout,
                    Some(&plan.apart[piece]),
                    true,
                    false,
                    false,
                    Some(&furnished),
                    None,
                    spread,
                );
                if piece == 0 {
                    frame = work.frame.clone();
                }
                let built = work.builder();
                PieceBody {
                    piece: piece as i32,
                    chunked: crate::body::chunked(&built),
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
            .map(|funnel| funnel_meshes(&layout.blockers[funnel.blocker], funnel.foot))
            .collect();
        Bodies {
            pieces,
            decks,
            funnels,
        }
    }
}

/// A funnel standing on a blocker drawn apart, broken off at `foot` (StructureView's).
pub fn funnel_meshes(blocker: &ShipBlocker, foot: f64) -> FunnelMeshes {
    let radius = blocker.radius as f32;
    let at = |height: f32| axes::point_of(blocker.centre.x, height as f64, blocker.centre.y);
    let bottom = blocker.bottom as f32;
    let foot_at = foot as f32;
    let top = blocker.top as f32 - ship_drawing::BLOCKER_SHORT;
    let casing = (foot_at > bottom).then(|| {
        let mut mesh = MeshBuilder::new(ship_drawing::PAINTS);
        let funnel = ShipPaint::Funnel.index();
        mesh.cylinder(
            funnel,
            at(bottom),
            radius,
            foot_at - bottom,
            FUNNEL_SIDES,
            false,
        );
        mesh
    });
    let mut standing = MeshBuilder::new(ship_drawing::PAINTS);
    if top > foot_at {
        // Buff to her black top, the fifth of her height her drawing gives a funnel.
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

/// A builder with nothing set to sort what is drawn into it after (`Bodywork::builder`).
fn bare(mut mesh: MeshBuilder) -> MeshBuilder {
    mesh.indoors = None;
    mesh.coat = None;
    mesh.dado = None;
    mesh.dado_rail = None;
    mesh.fit = None;
    mesh.seams = None;
    mesh
}

/// Works run on half the machine's threads, this one among them: her bodies are worked out
/// while the match and the bots run on the rest.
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
