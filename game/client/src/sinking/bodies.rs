//! Her body piece by piece (Unity's `DrawingWork`: each piece's body worked out on workers,
//! the whole of her first, then each piece she parts into, `Pieces.Drawn`), each without the
//! decks that collapse (`DrawnApart`); and those decks drawn apart to break up as they land
//! (`DeckWreck`: a rim, its shards, its loose planks and the torn ends left on the walls),
//! sorted into her indoor faces as her body is (`ship_drawing::inside`). Pure arithmetic over
//! her plan: worked out off the window thread, uploaded on it (`gpu`).

use super::plan::SinkingPlan;
use drawing::bodywork::{Bodywork, Spread};
use drawing::deck_wreck::DeckWreck;
use drawing::{ship_drawing, MeshBuilder};
use std::collections::HashSet;

/// One piece of her body: its number and its faces (an indoor builder in it).
pub struct PieceBody {
    pub piece: i32,
    pub built: MeshBuilder,
}

/// A collapsing deck's meshes, in her ship space: the deck's node holds the rim, the shards
/// and the loose planks; the torn ends hang on her.
pub struct DeckMeshes {
    pub rim: MeshBuilder,
    pub shards: Vec<MeshBuilder>,
    pub loose: Option<MeshBuilder>,
    pub torn: Option<MeshBuilder>,
}

/// Every piece of her body and every deck drawn apart.
pub struct Bodies {
    pub pieces: Vec<PieceBody>,
    pub decks: Vec<DeckMeshes>,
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
                PieceBody {
                    piece: piece as i32,
                    built: work.builder(),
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
        Bodies { pieces, decks }
    }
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
