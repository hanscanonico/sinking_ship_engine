//! The bots' walk graphs per footing, rebuilt as the frame or a watertight leaf moves.

use crate::ai::seen_once::{SeenFacts, SeenOnce};
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::faces::{Faces, Frame, Up};
use crate::index_rules::IndexRules;
use crate::match_config::MatchConfig;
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

/// A ShapeWarmer's "walk" kit for a piece's decks (the C#'s `object[] { faces, graph }`).
pub struct WalkKit {
    pub faces: Shared<Faces>,
    pub graph: Shared<WalkGraph>,
}

/// A ShapeWarmer's "walk" kit for a frame (the C#'s `object[] { layout, surfaces, graph }`).
pub struct FrameKit {
    pub layout: Arc<ShipLayout>,
    pub surfaces: Shared<Surfaces>,
    pub graph: Shared<WalkGraph>,
}

/// A snapshot's broken railings and crates (FactsOf), the same for every bot of the match.
#[derive(Clone, Debug)]
pub struct Facts {
    seen: Arc<SeenFacts>,
    made: i32,
}

impl std::ops::Deref for Facts {
    type Target = SeenFacts;

    fn deref(&self) -> &SeenFacts {
        &self.seen
    }
}

impl Facts {
    /// The same `made`: the C#'s one object (BotFloorsTests' `ReferenceEquals`).
    pub fn made(&self) -> i32 {
        self.made
    }
}

struct Honoured {
    pub surfaces: Shared<Surfaces>,
    pub pose: Arc<ShipPose>,
    pub facts: i32,
}

/// Per footing (a piece and a frame), a walk graph built when a bot first stands there.
pub struct BotFloors {
    deck: Shared<WalkGraph>,
    config: Arc<MatchConfig>,
    rules: Arc<BrawlRules>,
    faces: Shared<Faces>,
    pieces: Option<Shared<Pieces>>,
    graphs: IndexMap<i32, Shared<WalkGraph>>,
    /// Pieces whose ShapeWarmer kits were already claimed.
    claimed: IndexSet<i32>,
    facts: IndexMap<i32, Arc<Facts>>,
    /// From the newest tick a bot reads to the oldest the slowest does (ReadsBack).
    kept: i32,
    seen: Arc<SeenOnce>,
    /// Honoured again with the same, left as it stands: a reaction's bots read one snapshot.
    honoured: IndexMap<i32, Honoured>,
    worked_out: i32,
    /// Per prop: a body pushes it aside, so it is no wall to a bot (ADR 0285).
    pushed: Vec<bool>,
}

impl BotFloors {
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
        let pushed = (config.ship.props.iter())
            .map(|prop| prop.prop_kind().is_some_and(|kind| kind.gives_way))
            .collect();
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
            pushed,
        }
    }

    /// Enough facts kept that each is worked out once however the bots' delays interleave.
    pub fn reads_back(&mut self, ticks: i32) {
        self.kept = SimMath::max_i32(self.kept, ticks + 1);
        self.seen.reads_back(ticks);
    }

    pub fn seen_once(&self) -> &Arc<SeenOnce> {
        &self.seen
    }

    pub fn facts_worked_out(&self) -> i32 {
        self.worked_out
    }

    /// The one number Graph, Honour and Framed read; on the whole ship it is the frame.
    pub fn footing(piece: i32, up: i32) -> i32 {
        (piece * Faces::UP_COUNT) + up
    }

    /// Leaves where the pose a bot reads has them, not the sinking's own; none: as last built.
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

    /// Built once a match by its first asker (ADR 0010, 0020); None while a leaf slides.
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

    /// Kept under "walk-like", built by its first asker: a bot or a ShapeWarmer ahead of them.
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
                // Over the stock's Surfaces, shared by every reader of the piece (Pieces.Faces).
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

    /// Decks get the broken railings and crates, turned-up faces neither (Faces, MatchJump).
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
        // Stood as her cargo is, a ware on a stair shut the stair to every bot.
        let (decks, ramps) = (
            self.config.ship.platforms.len(),
            self.config.ship.ramps.len(),
        );
        let stairs = decks as i32..(decks + ramps) as i32;
        let walls: Vec<PropState> = (facts.props.iter())
            .filter(|prop| {
                let pushed = self.pushed.get(prop.prop as usize) == Some(&true);
                !(pushed && stairs.contains(&prop.surface))
            })
            .cloned()
            .collect();
        if piece == 0 {
            surfaces
                .borrow_mut()
                .honour(pose, Some(&facts.broken), Some(&walls), false);
        } else {
            self.pieces_of()
                .borrow_mut()
                .honour(piece, pose, &facts.broken, &walls, false);
        }
    }

    /// Shared by every bot: a snapshot's railing_hp and props must not change once read.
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

        // The crates are the match's, made once (SeenOnce), never copied (ADR 0015).
        self.worked_out += 1;
        let made = Arc::new(Facts {
            seen: self.seen.facts(seen),
            made: self.worked_out,
        });
        self.facts.insert(tick, Arc::clone(&made));
        made
    }

    /// Worked out once per snapshot, pose and piece for every bot (SeenOnce); read only.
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

    pub fn framed(&mut self, pose: &Arc<ShipPose>, at: i32) -> Arc<ShipPose> {
        let piece = at / Faces::UP_COUNT;
        let faces = self.faces_of(at);
        let framed = faces
            .borrow_mut()
            .framed(&pose.of_piece(piece), at % Faces::UP_COUNT);
        framed
    }

    /// Ship space's, or a piece's in its own space. C# defaults: piece = 0.
    pub fn surfaces(&mut self, piece: i32) -> Shared<Surfaces> {
        if piece == 0 {
            return self.deck.borrow().surfaces();
        }

        let faces = self.faces_of(piece * Faces::UP_COUNT);
        let surfaces = faces.borrow_mut().surfaces(Up::Deck as i32, None);
        surfaces
    }

    /// Under 1 for a crawler (BrawlRules.HeightAt). C# defaults: piece = 0.
    pub fn height_share(&mut self, feet: Vec3, piece: i32) -> f64 {
        let surfaces = self.surfaces(piece);
        let height = self.rules.height_at(&surfaces.borrow(), feet);
        height / self.rules.body_height
    }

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
