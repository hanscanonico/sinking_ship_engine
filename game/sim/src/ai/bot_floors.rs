//! The ship as bots find their way about her at the moment's attitude: a walk graph of the floors
//! of the match's frame, rebuilt as the frame changes or a watertight leaf moves in the pose a bot
//! reads; once she breaks, each piece has its own (Footing). Shared by a match's bots.

use crate::ai::seen_once::{SeenFacts, SeenOnce};
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::faces::{Faces, Frame, Up};
use crate::index_rules::IndexRules;
use crate::match_config::MatchConfig;
use crate::pieces::Pieces;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::snapshot_field::{SnapValue, Snapshot};
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use indexmap::IndexSet;
use std::sync::{Arc, OnceLock};

/// What a ShapeWarmer offers a match with bots under a piece's "walk" key for its decks (the C#'s `object[] { faces, graph }`): the bots' own faces of the piece and its decks' walk graph.
pub struct WalkKit {
    pub faces: Shared<Faces>,
    pub graph: Shared<WalkGraph>,
}

/// What a ShapeWarmer offers under a frame's "walk" key (the C#'s `object[] { layout, surfaces, graph }`): the bots' own frame of a piece with each door so far shut, and its walk graph.
pub struct FrameKit {
    pub layout: Arc<ShipLayout>,
    pub surfaces: Shared<Surfaces>,
    pub graph: Shared<WalkGraph>,
}

/// The railings a snapshot has broken and its crates (FactsOf), as one floors hands them out: what every bot of the match reads of that snapshot (SeenFacts, `broken` and `props`), and which working out of these floors they are.
#[derive(Clone, Debug)]
pub struct Facts {
    seen: Arc<SeenFacts>,
    /// Which working out made these (BotFloors.FactsWorkedOut): the C#'s reference to them.
    made: i32,
}

impl std::ops::Deref for Facts {
    type Target = SeenFacts;

    fn deref(&self) -> &SeenFacts {
        &self.seen
    }
}

impl Facts {
    /// Which working out made these: two facts made by the same are the C#'s one object, the
    /// same broken list and crates handed to every bot (BotFloorsTests' `ReferenceEquals`).
    pub fn made(&self) -> i32 {
        self.made
    }
}

/// What a footing was last honoured with (Honour).
struct Honoured {
    pub surfaces: Shared<Surfaces>,
    pub pose: Arc<ShipPose>,
    pub facts: i32,
}

/// Per footing (a piece and a frame), the walk graph of its floors, built the first time a bot
/// stands there and asked of that frame's Surfaces; each answer is for the pose it is handed.
pub struct BotFloors {
    deck: Shared<WalkGraph>,
    config: Arc<MatchConfig>,
    rules: Arc<BrawlRules>,
    faces: Shared<Faces>,
    pieces: Option<Shared<Pieces>>,
    graphs: IndexMap<i32, Shared<WalkGraph>>,
    /// The pieces whose faces were asked for: those a ShapeWarmer built ahead taken.
    claimed: IndexSet<i32>,
    /// Per snapshot tick, what FactsOf worked out from it.
    facts: IndexMap<i32, Arc<Facts>>,
    /// How many snapshots' facts are kept: one for every tick from the newest a bot reading these floors reads to the oldest the slowest of them does (ReadsBack).
    kept: i32,
    /// What the match's bots make once of each snapshot (SeenOnce): these floors' facts are a snapshot's from there, as are the seats a view of them is shown.
    seen: Arc<SeenOnce>,
    /// Per footing honoured on its decks, its Surfaces, the pose and the facts it was last honoured with: honoured again with the same, it is left as it stands — the bots of one reaction read one snapshot, and a laid saloon is stood once for them all.
    honoured: IndexMap<i32, Honoured>,
    worked_out: i32,
}

impl BotFloors {
    /// The floors of a config's ship, her decks' walk graph deck.
    pub fn new(deck: Shared<WalkGraph>, config: Arc<MatchConfig>) -> Self {
        let rules = Arc::clone(&config.rules);
        let surfaces = deck.borrow().surfaces();
        let faces = Shared::new(Faces::new(
            Arc::clone(&config.ship),
            surfaces,
            rules.brace_holds_to,
            true,
            Some(config.shapes()),
            0,
        ));
        let seen = SeenOnce::of(&config);
        BotFloors {
            deck,
            config,
            rules,
            faces,
            pieces: None,
            graphs: IndexMap::new(),
            claimed: IndexSet::new(),
            facts: IndexMap::new(),
            kept: 1,
            seen,
            honoured: IndexMap::new(),
            worked_out: 0,
        }
    }

    /// A bot reads these floors so many ticks back (BotProfile.ReactionTicks): enough snapshots' facts are kept that each is worked out once however its readings by bots of every delay interleave.
    pub fn reads_back(&mut self, ticks: i32) {
        self.kept = SimMath::max_i32(self.kept, ticks + 1);
        self.seen.reads_back(ticks);
    }

    /// What the match's bots make once of each snapshot, these floors' bot among them.
    pub fn seen_once(&self) -> &Arc<SeenOnce> {
        &self.seen
    }

    /// How many times a snapshot's broken railings and crates were worked out (FactsOf).
    pub fn facts_worked_out(&self) -> i32 {
        self.worked_out
    }

    /// The footing of a body on a piece of her (Pieces) standing in the frame up (Faces.Up): the one number Graph, Honour and Framed read. On the whole ship it is the frame.
    pub fn footing(piece: i32, up: i32) -> i32 {
        (piece * Faces::UP_COUNT) + up
    }

    /// The walk graph of a footing, over its frame's Surfaces with the watertight doors' leaves
    /// where a pose has them (Faces.Surfaces): the pose a bot reads, not the sinking's own; without
    /// one, as last built.
    pub fn graph(&mut self, at: i32, pose: Option<&Arc<ShipPose>>) -> Shared<WalkGraph> {
        if at == Up::Deck as i32 {
            return self.deck.clone();
        }

        let faces = self.faces_of(at);
        let up = at % Faces::UP_COUNT;
        if let Some(pose) = pose {
            if up != Up::Deck as i32 {
                let shut = faces.borrow().shut_of(Some(pose));
                if !faces.borrow().holds(up, &shut) {
                    // The frame and its graph as a ShapeWarmer built them ahead (ShapeStock).
                    let key = ShapeStock::key_up("walk", at / Faces::UP_COUNT, up, &shut);
                    let kit = self.config.shapes().claim(&key);
                    if let Some(Ok(kit)) = kit.map(|kit| kit.downcast::<FrameKit>()) {
                        faces
                            .borrow_mut()
                            .adopt(up, &shut, &kit.layout, &kit.surfaces);
                        self.graphs.insert(at, kit.graph.clone());
                    }
                }
            }
        }

        let surfaces = faces.borrow_mut().surfaces(up, pose);
        let built = self
            .graphs
            .get(&at)
            .filter(|graph| Shared::ptr_eq(&graph.borrow().surfaces(), &surfaces))
            .cloned();
        match built {
            Some(graph) => graph,
            None => {
                let graph = match self.like(at, &faces) {
                    Some(like) => WalkGraph::built_like(&like, surfaces),
                    None => {
                        let layout = faces.borrow_mut().layout(up);
                        WalkGraph::new(layout, surfaces, Arc::clone(&self.rules))
                    }
                };
                let graph = Shared::new(graph);
                self.graphs.insert(at, graph.clone());
                graph
            }
        }
    }

    /// The walk graph every bot's floors copy for a footing whose frame is one for all (a piece's
    /// decks, or every watertight door at rest), built once a match by the first bot to need it
    /// while the others wait (ADR 0010, ADR 0020). None for a frame with a leaf sliding.
    fn like(&mut self, at: i32, faces: &Shared<Faces>) -> Option<Arc<WalkGraph>> {
        let piece = at / Faces::UP_COUNT;
        let up = at % Faces::UP_COUNT;
        let shut = if up == Up::Deck as i32 {
            Vec::new()
        } else {
            let shut = faces.borrow().shut_built(up)?.to_vec();
            if !Faces::at_rest(&shut) {
                return None;
            }
            shut
        };
        let stock = self.config.shapes();
        let grid = self.config.grid();
        Some(Self::like_in(
            &stock,
            &grid,
            &self.rules,
            faces,
            piece,
            up,
            &shut,
        ))
    }

    /// The graph `like` copies for a piece's frame with each door so far shut, kept in a stock
    /// under "walk-like" and built by its first asker: a bot, or a ShapeWarmer ahead of them all
    /// (its own faces of the piece, which build the same frame).
    pub(crate) fn like_in(
        stock: &ShapeStock,
        grid: &Arc<IndexRules>,
        rules: &Arc<BrawlRules>,
        faces: &Shared<Faces>,
        piece: i32,
        up: i32,
        shut: &[f64],
    ) -> Arc<WalkGraph> {
        let once = stock.take(
            &ShapeStock::key_up("walk-like", piece, up, shut),
            OnceLock::<Arc<WalkGraph>>::new,
        );
        let graph = once.get_or_init(|| {
            let frame = if up == Up::Deck as i32 {
                // Her piece's decks as its Faces builds them (Pieces.Faces): over the
                // Surfaces kept in the stock for every reader of that piece.
                let layout = faces.borrow_mut().layout(up);
                let deck = stock.take(&ShapeStock::key("deck", piece), || {
                    Surfaces::new(Arc::clone(&layout), Some(Arc::clone(grid)), None)
                });
                let own = Surfaces::new(Arc::clone(&layout), None, Some(&deck));
                Frame::new(layout, Shared::new(own))
            } else {
                faces.borrow().frame_of(up, shut)
            };
            Arc::new(WalkGraph::new(
                frame.layout,
                frame.surfaces,
                Arc::clone(rules),
            ))
        });
        Arc::clone(graph)
    }

    /// Stands a footing's Surfaces as a player sees them in a snapshot, under a pose read in its frame: on its piece's decks with the railings the snapshot has broken and its crates; the faces it turns up have neither (Faces), whatever a snapshot jumped onto one still holds (MatchJump).
    pub fn honour(&mut self, at: i32, pose: &Arc<ShipPose>, seen: &Snapshot) {
        let surfaces = self.graph(at, Some(pose)).borrow().surfaces();
        let piece = at / Faces::UP_COUNT;
        if at % Faces::UP_COUNT != Up::Deck as i32 {
            surfaces.borrow_mut().honour(pose, None, None, false);
            return;
        }

        let facts = self.facts_of(seen);
        if let Some(with) = self.honoured.get(&at) {
            if Shared::ptr_eq(&with.surfaces, &surfaces)
                && Arc::ptr_eq(&with.pose, pose)
                && with.facts == facts.made
            {
                return;
            }
        }

        self.honoured.insert(
            at,
            Honoured {
                surfaces: surfaces.clone(),
                pose: Arc::clone(pose),
                facts: facts.made,
            },
        );
        if piece == 0 {
            surfaces
                .borrow_mut()
                .honour(pose, Some(&facts.broken), Some(&facts.props), false);
        } else {
            self.pieces_of()
                .borrow_mut()
                .honour(piece, pose, &facts.broken, &facts.props, false);
        }
    }

    /// A snapshot's broken railings and crates, worked out once for every bot reading it (known by
    /// its tick and its shared arrays); the oldest tick kept goes first. Read only: every bot gets
    /// the same facts, so a snapshot's railing_hp and props must not be edited once read.
    pub fn facts_of(&mut self, seen: &Snapshot) -> Arc<Facts> {
        let tick = match seen.get("tick") {
            Some(SnapValue::Int(tick)) => *tick,
            other => panic!("a snapshot's tick: {other:?}"),
        };
        let kept = self.facts.get(&tick);
        if let Some(kept) = kept {
            if kept.of(seen) {
                return Arc::clone(kept);
            }
        }

        if kept.is_none() && self.facts.len() as i32 >= self.kept {
            let oldest = self.facts.keys().copied().min().unwrap_or(i32::MAX);
            self.facts.shift_remove(&oldest);
        }

        // The crates themselves are the match's, made by the first bot to read the snapshot
        // (SeenOnce) and never copied for a reading (ADR 0015); the working out is these floors'.
        self.worked_out += 1;
        let made = Arc::new(Facts {
            seen: self.seen.facts(seen),
            made: self.worked_out,
        });
        self.facts.insert(tick, Arc::clone(&made));
        made
    }

    /// A snapshot with every seat's points in a piece's space under a pose (Pieces.SeenFrom), worked out once for every bot of the match that reads that snapshot under that pose on that piece (SeenOnce): they carry every seat the same way. Read only, as the snapshot is.
    pub fn seen_from(
        &self,
        snapshot: &Arc<Snapshot>,
        piece: i32,
        pose: &Arc<ShipPose>,
    ) -> Arc<Snapshot> {
        if pose.pieces.is_empty() {
            return Arc::clone(snapshot);
        }

        self.seen.seen_from(snapshot, piece, pose)
    }

    /// A pose — the whole ship's — as a footing reads it: its piece's, in its frame (Faces.Framed).
    pub fn framed(&mut self, pose: &Arc<ShipPose>, at: i32) -> Arc<ShipPose> {
        let piece = at / Faces::UP_COUNT;
        let faces = self.faces_of(at);
        let framed = faces
            .borrow_mut()
            .framed(&pose.of_piece(piece), at % Faces::UP_COUNT);
        framed
    }

    /// Her decks' Surfaces, ship space's — or a piece's, its space's: what a bot's eyes ask whom they see.
    /// C# defaults: piece = 0.
    pub fn surfaces(&mut self, piece: i32) -> Shared<Surfaces> {
        if piece == 0 {
            return self.deck.borrow().surfaces();
        }

        let faces = self.faces_of(piece * Faces::UP_COUNT);
        let surfaces = faces.borrow_mut().surfaces(Up::Deck as i32, None);
        surfaces
    }

    /// The share of a standing body's height a body with its feet at a point on a piece stands at, her decks its floors (BrawlRules.HeightAt): under 1 for a crawler, whose eyes are as much lower.
    /// C# defaults: piece = 0.
    pub fn height_share(&mut self, feet: Vec3, piece: i32) -> f64 {
        let surfaces = self.surfaces(piece);
        let height = self.rules.height_at(&surfaces.borrow(), feet);
        height / self.rules.body_height
    }

    /// The faces of a footing's piece: the whole ship's, or a piece's (Pieces.Faces), those a ShapeWarmer built ahead taken the first time they are asked for.
    fn faces_of(&mut self, at: i32) -> Shared<Faces> {
        let piece = at / Faces::UP_COUNT;
        if piece == 0 {
            return self.faces.clone();
        }

        if self.claimed.insert(piece) {
            // Its faces and its decks' graph as a ShapeWarmer built them ahead (ShapeStock).
            let key = ShapeStock::key_up("walk", piece, Up::Deck as i32, &[]);
            let kit = self.config.shapes().claim(&key);
            if let Some(Ok(kit)) = kit.map(|kit| kit.downcast::<WalkKit>()) {
                let adopted = self.pieces_of().borrow_mut().adopt(piece, &kit.faces);
                if adopted {
                    self.graphs
                        .insert(piece * Faces::UP_COUNT, kit.graph.clone());
                }
            }
        }

        let faces = self.pieces_of().borrow_mut().faces(piece);
        faces
    }

    fn pieces_of(&mut self) -> Shared<Pieces> {
        if self.pieces.is_none() {
            self.pieces = Some(Shared::new(Pieces::new(
                Arc::clone(&self.config.ship),
                self.config.schedule(),
                self.faces.clone(),
                self.rules.brace_holds_to,
                true,
                self.config.sea(),
                Some(self.config.shapes()),
            )));
        }

        self.pieces.clone().expect("made above")
    }
}
