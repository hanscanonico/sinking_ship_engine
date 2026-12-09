//! The ship as bots find their way about her at the attitude of the moment (§5b.3, D10, SH32):
//! a walk graph of the floors of the frame the match stands in — her own layout's on her decks;
//! on any other face, the faces turned up then (Faces) — built the first time a bot stands in
//! that frame, and asked of the frame's own Surfaces. Her faces are square to her axes, so the
//! floors of the moment change only as the frame does: the graph is rebuilt then, and when a
//! watertight door's leaf moves in the pose a bot reads (D10) — not every tick, and not
//! between. "Down" is the pose's, read in that frame (Faces.Framed). Once she has broken (SH33)
//! each piece of her (Pieces) has its own graphs, of its own floors alone, so no way a bot
//! finds crosses between two pieces: what a bot stands on is a footing — a piece and a frame
//! (Footing). Shared by the bots of one match, as the walk graph is: each answers only for the
//! pose it is handed.
//!
//! Ported from the C# `Ai/BotFloors.cs`. The C# knows a snapshot's arrays and a Facts by
//! reference: here the arrays are the snapshot's own `Arc`s, and a Facts carries the number
//! of its working out (`made`) for Honour to tell one from another. A ShapeWarmer's kits
//! (the C#'s `object[]`) are `WalkKit` and `FrameKit`.

use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::faces::{Faces, Frame, Up};
use crate::index_rules::IndexRules;
use crate::match_config::MatchConfig;
use crate::match_state::MatchState;
use crate::pieces::Pieces;
use crate::prop_state::PropState;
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

/// The railings a snapshot has broken and its crates (FactsOf), and the arrays of the snapshot they were worked out from.
#[derive(Clone, Debug)]
pub struct Facts {
    pub broken: Vec<i32>,
    pub props: Vec<PropState>,
    railing_hp: Arc<Vec<f64>>,
    props_of: Arc<Vec<Arc<Snapshot>>>,
    /// Which working out made these (BotFloors.FactsWorkedOut): the C#'s reference to them.
    made: i32,
}

impl Facts {
    /// A snapshot's, its crates each made from its entry — or, the very entry an earlier snapshot had, the crate the earlier made of it: a laid saloon at rest is made once. Its list of them is made as long as they are at once: a liner has hundreds, and a snapshot's are worked out every tick.
    /// C# defaults: earlier = null.
    pub fn new(seen: &Snapshot, earlier: Option<&Facts>) -> Self {
        let railing_hp = match seen.get("railing_hp") {
            Some(SnapValue::Amounts(hp)) => Arc::clone(hp),
            other => panic!("a snapshot's railing_hp: {other:?}"),
        };
        let props_of = match seen.get("props") {
            Some(SnapValue::Records(props)) => Arc::clone(props),
            other => panic!("a snapshot's props: {other:?}"),
        };
        let broken = MatchState::broken_in(&railing_hp);
        let mut props = Vec::with_capacity(props_of.len());
        for (index, entry) in props_of.iter().enumerate() {
            let before = earlier.and_then(|earlier| {
                earlier
                    .props_of
                    .get(index)
                    .filter(|before| Arc::ptr_eq(before, entry))
                    .map(|_| earlier.props[index].clone())
            });
            props.push(before.unwrap_or_else(|| PropState::from_dict(entry)));
        }

        Facts {
            broken,
            props,
            railing_hp,
            props_of,
            made: 0,
        }
    }

    /// Whether these are a snapshot's: worked out from its own railing and crate arrays.
    pub fn of(&self, seen: &Snapshot) -> bool {
        let railings = matches!(seen.get("railing_hp"), Some(SnapValue::Amounts(hp)) if Arc::ptr_eq(hp, &self.railing_hp));
        let props = matches!(seen.get("props"), Some(SnapValue::Records(props)) if Arc::ptr_eq(props, &self.props_of));
        railings && props
    }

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

/// The ship as bots find their way about her at the attitude of the moment (§5b.3, D10, SH32): a walk graph of the floors of the frame the match stands in — her own layout's on her decks; on any other face, the faces turned up then (Faces) — built the first time a bot stands in that frame, and asked of the frame's own Surfaces. Her faces are square to her axes, so the floors of the moment change only as the frame does: the graph is rebuilt then, and when a watertight door's leaf moves in the pose a bot reads (D10) — not every tick, and not between. "Down" is the pose's, read in that frame (Faces.Framed). Once she has broken (SH33) each piece of her (Pieces) has its own graphs, of its own floors alone, so no way a bot finds crosses between two pieces: what a bot stands on is a footing — a piece and a frame (Footing). Shared by the bots of one match, as the walk graph is: each answers only for the pose it is handed.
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
    /// The facts last worked out, whose crates the next may share (Facts).
    newest: Option<Arc<Facts>>,
    /// Per footing honoured on its decks, its Surfaces, the pose and the facts it was last honoured with: honoured again with the same, it is left as it stands — the bots of one reaction read one snapshot, and a laid saloon is stood once for them all.
    honoured: IndexMap<i32, Honoured>,
    worked_out: i32,
    /// The snapshot and the pose seats were last carried into a piece's space under (SeenFrom), and per piece what that made: worked out once for every bot reading that snapshot on that piece, as its facts are.
    seen_of: Option<Arc<Snapshot>>,
    seen_under: Option<Arc<ShipPose>>,
    seen_from: IndexMap<i32, Arc<Snapshot>>,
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
            newest: None,
            honoured: IndexMap::new(),
            worked_out: 0,
            seen_of: None,
            seen_under: None,
            seen_from: IndexMap::new(),
        }
    }

    /// A bot reads these floors so many ticks back (BotProfile.ReactionTicks): enough snapshots' facts are kept that each is worked out once however its readings by bots of every delay interleave.
    pub fn reads_back(&mut self, ticks: i32) {
        self.kept = SimMath::max_i32(self.kept, ticks + 1);
    }

    /// How many times a snapshot's broken railings and crates were worked out (FactsOf).
    pub fn facts_worked_out(&self) -> i32 {
        self.worked_out
    }

    /// The footing of a body on a piece of her (Pieces) standing in the frame up (Faces.Up): the one number Graph, Honour and Framed read. On the whole ship it is the frame.
    pub fn footing(piece: i32, up: i32) -> i32 {
        (piece * Faces::UP_COUNT) + up
    }

    /// The walk graph of a footing (Footing), over its frame's Surfaces with the watertight doors' leaves where a pose has them (Faces.Surfaces) — the pose a bot reads, not the sinking's own; without one, as last built.
    /// C# defaults: pose = null.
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

    /// The walk graph every bot's floors copy for a footing whose frame is one for them all —
    /// a piece's decks, or a frame with every watertight door at rest — built once a match by
    /// the first bot to need it, over a Surfaces of its own never honoured, the others waiting
    /// for it rather than building it too (ADR 0010, ADR 0020). Building reads only what a
    /// Surfaces is built with (WalkGraph::built_like), so a copy is the graph each would have
    /// built. None for a frame with a leaf sliding, which each builds as the C# does.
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

    /// The railings a snapshot has broken and its crates, worked out once for every bot reading that snapshot: its tick names it, and its own railing and crate arrays, which every perceived copy of it shares (BotView), tell it from another snapshot of the same tick. The oldest tick kept gives way to a new one: bots read ticks forward, so it is the one none reads again. Read only, both ways: every bot is handed the same facts, and a snapshot's railing_hp and props must not be edited in place once read.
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

        self.worked_out += 1;
        let mut made = Facts::new(seen, self.newest.as_deref());
        made.made = self.worked_out;
        // Kept whole and handed out by reference, as the C# hands out its one object: a
        // liner's hundreds of crates are never copied for a reading (ADR 0015).
        let made = Arc::new(made);
        self.facts.insert(tick, Arc::clone(&made));
        self.newest = Some(Arc::clone(&made));
        made
    }

    /// A snapshot with every seat's points in a piece's space under a pose (Pieces.SeenFrom), worked out once for every bot that reads that snapshot under that pose on that piece: the same snapshot, the same pose and the same piece carry every seat the same way. Read only, as the snapshot is.
    pub fn seen_from(
        &mut self,
        snapshot: &Arc<Snapshot>,
        piece: i32,
        pose: &Arc<ShipPose>,
    ) -> Arc<Snapshot> {
        if pose.pieces.is_empty() {
            return Arc::clone(snapshot);
        }

        let same = self
            .seen_of
            .as_ref()
            .is_some_and(|seen| Arc::ptr_eq(seen, snapshot))
            && self
                .seen_under
                .as_ref()
                .is_some_and(|under| Arc::ptr_eq(under, pose));
        if !same {
            self.seen_of = Some(Arc::clone(snapshot));
            self.seen_under = Some(Arc::clone(pose));
            self.seen_from.clear();
        }

        self.seen_from
            .entry(piece)
            .or_insert_with(|| Pieces::seen_from(snapshot, piece, pose))
            .clone()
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
