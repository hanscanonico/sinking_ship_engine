//! What of her body one worker draws at a time (Unity's `BodyRun`, `ShipDrawing::body`): a
//! run of her decks; the beams under a run of her rooms' deckheads, or their cornices; her
//! stairs; a run of her blockers; her ladders, a stretch of her shell's lofts, or her stern
//! and her deck plating — each in Body's order, so the runs of a large ship shared out between
//! workers, each drawn into builders of its own and appended in turn, are the faces one
//! builder draws, in the same order, to the bit (Bodywork). Most of a Titanic's load was her
//! body drawn on one worker (#312), and then on a dozen in runs, one of them as dear as a few
//! others together.

use crate::mesh_builder;
use crate::ship_drawing;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;

#[derive(Clone, Debug, PartialEq)]
pub struct BodyRun {
    /// Her decks drawn, from and short of, by their number in her layout.
    pub platforms_from: usize,
    pub platforms_to: usize,

    /// The rooms whose deckheads' beams are drawn, from and short of, by their number in her
    /// layout (DeckheadBeams).
    pub beams_from: usize,
    pub beams_to: usize,

    /// The rooms whose cornices are drawn, from and short of (Cornices).
    pub cornices_from: usize,
    pub cornices_to: usize,

    /// Whether her stairs are drawn.
    pub stairs: bool,

    /// Her blockers drawn, from and short of, by their number in her layout.
    pub blockers_from: usize,
    pub blockers_to: usize,

    /// Whether her ladders are drawn.
    pub ladders: bool,

    /// The stretch of her shell's lofts drawn, from and short of, in LOFT_SHARES of her
    /// stations, aft to fore (HullDrawing.Into).
    pub lofts_from: usize,
    pub lofts_to: usize,

    /// Whether the rest of her hull is drawn: her stern, her deck plating out to her shell,
    /// her stern's and her hull's gear and her head's knee.
    pub stern: bool,

    /// About what drawing it costs, in the pieces of her faces it asks indoors or out (Of):
    /// the dearest runs are given out first (Bodywork).
    pub weight: f64,
}

/// The shares her stations are cut in for her lofts' stretches.
pub const LOFT_SHARES: usize = 8;

/// A ship with no more blockers than this is drawn whole, a worker's setting up dearer than
/// what sharing her out would save.
pub const ALONE: usize = 1500;

/// How many runs of about the same weight a large ship's body is shared out in: dozens to a
/// worker, so however a run's weight misjudges it, the last to finish is short — a Titanic's
/// workers each busy within a tenth of the others (#312).
pub const SHARES: usize = 512;

/// What the parts of her body that are not one box each cost, in pieces of faces: the beams
/// under a room's deckhead and its cornice, worked out and drawn, and her lofts and her
/// stern's plating per metre of her length — roughly as a Titanic's were timed (#312).
pub(crate) const BEAM_PIECES: f64 = 60.0;
pub(crate) const CORNICE_PIECES: f64 = 12.0;
pub(crate) const LOFT_PIECES: f64 = 300.0;
pub(crate) const STERN_PIECES: f64 = 40.0;

/// What a blocker or a deck costs over the pieces of its faces: what is asked of it before it
/// is drawn.
pub(crate) const ITEM_PIECES: f64 = 2.0;

impl Default for BodyRun {
    fn default() -> Self {
        BodyRun::whole()
    }
}

impl BodyRun {
    /// All of her body, as one builder draws it.
    pub fn whole() -> BodyRun {
        BodyRun {
            platforms_from: 0,
            platforms_to: usize::MAX,
            beams_from: 0,
            beams_to: usize::MAX,
            cornices_from: 0,
            cornices_to: usize::MAX,
            stairs: true,
            blockers_from: 0,
            blockers_to: usize::MAX,
            ladders: true,
            lofts_from: 0,
            lofts_to: LOFT_SHARES,
            stern: true,
            weight: 0.0,
        }
    }

    /// A run of nothing, to be given what it draws.
    fn none() -> BodyRun {
        BodyRun {
            platforms_to: 0,
            beams_to: 0,
            cornices_to: 0,
            stairs: false,
            blockers_to: 0,
            ladders: false,
            lofts_to: 0,
            stern: false,
            ..BodyRun::whole()
        }
    }
}

/// Her body in runs, in Body's order: runs of her decks, of her rooms' beams, of their
/// cornices, her stairs, runs of her blockers, her lofts' stretches — her ladders with the
/// first, her stern with the last —, each run as dear as a share of her whole (SHARES) or one
/// deck or blocker dearer; a ship with no more blockers than ALONE drawn whole.
pub fn of(layout: &ShipLayout, shares: usize, alone: usize) -> Vec<BodyRun> {
    let mut runs = Vec::new();
    if layout.blockers.len() <= alone {
        runs.push(BodyRun::whole());
        return runs;
    }

    let mut total = 0.0;
    let decks: Vec<f64> = layout
        .platforms
        .iter()
        .map(|platform| {
            let area = platform.area;
            ITEM_PIECES
                + pieces(
                    area.size.x,
                    ship_drawing::DECK_THICKNESS as f64,
                    area.size.y,
                )
        })
        .collect();
    total += decks.iter().sum::<f64>();

    let blockers: Vec<f64> = layout
        .blockers
        .iter()
        .map(|blocker| {
            ITEM_PIECES
                + if blocker.shape == BlockerShape::Box {
                    pieces(
                        blocker.area.size.x,
                        blocker.top - blocker.bottom,
                        blocker.area.size.y,
                    )
                } else {
                    ITEM_PIECES
                }
        })
        .collect();
    total += blockers.iter().sum::<f64>();

    let rooms = layout.rooms.len();
    let length = length(layout);
    let beams = rooms as f64 * BEAM_PIECES;
    let cornices = rooms as f64 * CORNICE_PIECES;
    let lofts = length * LOFT_PIECES;
    total += beams + cornices + lofts + (length * STERN_PIECES);
    let most = total / shares.max(1) as f64;

    cut(&decks, most, |from, to, weight| {
        runs.push(BodyRun {
            platforms_from: from,
            platforms_to: to,
            weight,
            ..BodyRun::none()
        });
    });

    let beam_runs = parts(beams, most, rooms);
    for part in 0..beam_runs {
        runs.push(BodyRun {
            beams_from: rooms * part / beam_runs,
            beams_to: rooms * (part + 1) / beam_runs,
            weight: beams / beam_runs as f64,
            ..BodyRun::none()
        });
    }

    let cornice_runs = parts(cornices, most, rooms);
    for part in 0..cornice_runs {
        runs.push(BodyRun {
            cornices_from: rooms * part / cornice_runs,
            cornices_to: rooms * (part + 1) / cornice_runs,
            weight: cornices / cornice_runs as f64,
            ..BodyRun::none()
        });
    }

    runs.push(BodyRun {
        stairs: true,
        weight: layout.ramps.len() as f64 * ITEM_PIECES,
        ..BodyRun::none()
    });

    cut(&blockers, most, |from, to, weight| {
        runs.push(BodyRun {
            blockers_from: from,
            blockers_to: to,
            weight,
            ..BodyRun::none()
        });
    });

    let loft_runs = LOFT_SHARES.min(parts(lofts, most, LOFT_SHARES));
    for part in 0..loft_runs {
        let stern = part == loft_runs - 1;
        runs.push(BodyRun {
            ladders: part == 0,
            lofts_from: LOFT_SHARES * part / loft_runs,
            lofts_to: LOFT_SHARES * (part + 1) / loft_runs,
            stern,
            weight: (lofts / loft_runs as f64) + if stern { length * STERN_PIECES } else { 0.0 },
            ..BodyRun::none()
        });
    }

    runs
}

/// About how many pieces a box's faces are cut in where they are fitted to her shell
/// (MeshBuilder.FitStep), each asked whether it looks into her: most of what drawing her costs.
pub fn pieces(x: f64, y: f64, z: f64) -> f64 {
    let step = mesh_builder::FIT_STEP as f64;
    let across = (x / step).ceil().max(1.0);
    let up = (y / step).ceil().max(1.0);
    let along = (z / step).ceil().max(1.0);
    2.0 * ((across * along) + (across * up) + (along * up))
}

/// Things in her layout's order cut into runs no dearer than most, but where one thing is
/// dearer alone.
fn cut(weights: &[f64], most: f64, mut run: impl FnMut(usize, usize, f64)) {
    let mut from = 0;
    let mut weight = 0.0;
    for (index, &each) in weights.iter().enumerate() {
        if index > from && weight + each > most {
            run(from, index, weight);
            from = index;
            weight = 0.0;
        }
        weight += each;
    }
    if weights.len() > from {
        run(from, weights.len(), weight);
    }
}

/// How many runs of about most each a weight is shared in, no more than things it is of.
fn parts(weight: f64, most: f64, things: usize) -> usize {
    let wanted = (weight / most.max(1e-9)).ceil();
    let wanted = if wanted.is_finite() && wanted > 0.0 {
        wanted.min(usize::MAX as f64) as usize
    } else {
        0
    };
    things.max(1).min(wanted).max(1)
}

/// Her length, from the aftmost of her decks to the foremost, in metres.
fn length(layout: &ShipLayout) -> f64 {
    let mut aft = f64::INFINITY;
    let mut fore = f64::NEG_INFINITY;
    for platform in &layout.platforms {
        aft = aft.min(platform.area.position.x);
        fore = fore.max(platform.area.position.x + platform.area.size.x);
    }
    if fore > aft {
        fore - aft
    } else {
        0.0
    }
}
