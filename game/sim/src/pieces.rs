//! A body lives in its piece's space; leaving its stretch it is carried across the world (Carry).

use crate::basis::Basis;
use crate::faces::Faces;
use crate::match_config::MatchConfig;
use crate::player_state::PlayerState;
use crate::prop_state::PropState;
use crate::rect2::Rect2;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_blocker::BlockerShape;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::ship_ramp::RampAxis;
use crate::sim_math::SimMath;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::piece_structure::PieceStructure;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_structure::ShipStructure;
use crate::snapshot_field::{SnapValue, Snapshot};
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

#[derive(Clone, Debug)]
struct CutPiece {
    pub layout: Arc<ShipLayout>,
    /// Per railing of the piece, hers.
    pub rails: Vec<i32>,
}

impl CutPiece {
    pub fn new(layout: Arc<ShipLayout>, rails: Vec<i32>) -> Self {
        CutPiece { layout, rails }
    }
}

/// What a match's bodies stand on: her decks, their faces as she turns, and her pieces.
pub struct Floors {
    pub surfaces: Shared<Surfaces>,
    pub faces: Shared<Faces>,
    pub pieces: Shared<Pieces>,
}

impl Floors {
    /// From the match's stock of shapes.
    pub fn of_match(config: &MatchConfig, schedule: &Arc<SinkSchedule>, keep_deg: f64) -> Floors {
        let stock = config.shapes();
        let grid = config.grid();
        let deck = ShapeStock::deck_of(&stock, &config.ship, &grid);
        let surfaces = Shared::new(Surfaces::new(
            Arc::clone(&config.ship),
            Some(grid),
            Some(&deck),
        ));
        let sea = config.sea();
        let turns = sea.capsized_movement;
        let faces = Shared::new(Faces::new(
            Arc::clone(&config.ship),
            surfaces.clone(),
            keep_deg,
            turns,
            Some(Arc::clone(&stock)),
            0,
        ));
        let pieces = Shared::new(Pieces::new(
            Arc::clone(&config.ship),
            Arc::clone(schedule),
            faces.clone(),
            keep_deg,
            turns,
            sea,
            Some(stock),
        ));
        Floors {
            surfaces,
            faces,
            pieces,
        }
    }
}

/// The whole ship first, then each piece she breaks into, its layout cut to its stretch.
pub struct Pieces {
    layout: Arc<ShipLayout>,
    schedule: Arc<SinkSchedule>,
    keep_deg: f64,
    turns: bool,
    tear: f64,
    ends: Vec2,
    layouts: IndexMap<i32, Arc<ShipLayout>>,
    faces: IndexMap<i32, Shared<Faces>>,
    rails: IndexMap<i32, Vec<i32>>,
    posed_from: IndexMap<i32, Option<Arc<ShipPose>>>,
    posed: IndexMap<i32, Arc<ShipPose>>,
    gone_from: IndexMap<i32, Vec<i32>>,
    gone: IndexMap<i32, Vec<i32>>,
    /// Shared by every reader of the match; none for pieces of their own.
    stock: Option<Arc<ShapeStock>>,
}

impl Pieces {
    /// Metres.
    pub const SLIVER: f64 = 1e-6;

    /// What SeenFrom carries into a piece's space.
    const SEAT_POINTS: [&'static str; 2] = ["pos", "climb_to"];
    const SEAT_SPEEDS: [&'static str; 2] = ["vel", "held_vel"];

    pub fn new(
        layout: Arc<ShipLayout>,
        schedule: Arc<SinkSchedule>,
        whole: Shared<Faces>,
        keep_deg: f64,
        turns: bool,
        sea: Arc<SeaPhysics>,
        stock: Option<Arc<ShapeStock>>,
    ) -> Self {
        let mut ends = Vec2::ZERO;
        if let Some(structure) = &layout.structure {
            if schedule.piece_count() > 1 {
                ends = PieceStructure::span_of(structure);
            }
        }

        let mut layouts = IndexMap::new();
        layouts.insert(0, Arc::clone(&layout));
        let mut faces = IndexMap::new();
        faces.insert(0, whole);
        let mut rails = IndexMap::new();
        rails.insert(0, Vec::new());
        Pieces {
            layout,
            schedule,
            keep_deg,
            turns,
            tear: sea.tear,
            ends,
            layouts,
            faces,
            rails,
            posed_from: IndexMap::new(),
            posed: IndexMap::new(),
            gone_from: IndexMap::new(),
            gone: IndexMap::new(),
            stock,
        }
    }

    pub fn count(&self) -> i32 {
        self.schedule.piece_count()
    }

    pub fn layout(&mut self, piece: i32) -> Arc<ShipLayout> {
        if !self.layouts.contains_key(&piece) {
            let made = match &self.stock {
                Some(stock) => {
                    let kept = stock.take(&ShapeStock::key("cut", piece), || self.cut_of(piece));
                    (*kept).clone()
                }
                None => self.cut_of(piece),
            };
            self.layouts.insert(piece, made.layout);
            self.rails.insert(piece, made.rails);
            self.posed_from.insert(piece, None);
        }

        Arc::clone(&self.layouts[&piece])
    }

    fn cut_of(&self, piece: i32) -> CutPiece {
        let span = self.schedule.span_of(piece);
        let mut rails = Vec::new();
        let structure = self.schedule.structure_of(piece);
        let layout = Self::cut(
            &self.layout,
            Some(&structure),
            span,
            self.ends,
            self.tear,
            &mut rails,
            false,
        );
        CutPiece::new(layout, rails)
    }

    pub fn faces(&mut self, piece: i32) -> Shared<Faces> {
        if !self.faces.contains_key(&piece) {
            let cut_layout = self.layout(piece);
            let grid = Arc::clone(&self.faces[&0].borrow().deck().borrow().rules);
            let like = self.stock.as_ref().map(|stock| {
                stock.take(&ShapeStock::key("deck", piece), || {
                    Surfaces::new(Arc::clone(&cut_layout), Some(Arc::clone(&grid)), None)
                })
            });
            let deck = Surfaces::new(Arc::clone(&cut_layout), Some(grid), like.as_deref());
            let faces = Faces::new(
                cut_layout,
                Shared::new(deck),
                self.keep_deg,
                self.turns,
                self.stock.clone(),
                piece,
            );
            self.faces.insert(piece, Shared::new(faces));
        }

        self.faces[&piece].clone()
    }

    /// Faces built over Layout(piece), taken unless its own are built.
    pub fn adopt(&mut self, piece: i32, faces: &Shared<Faces>) -> bool {
        if self.faces.contains_key(&piece) {
            return false;
        }

        self.layout(piece);
        self.faces.insert(piece, faces.clone());
        true
    }

    pub fn rail(&mut self, piece: i32, railing: i32) -> i32 {
        self.layout(piece);
        let rails = &self.rails[&piece];
        if rails.is_empty() {
            railing
        } else {
            rails[railing as usize]
        }
    }

    /// Piece 0 may be handed only the crates changed (`stood`).
    pub fn honour(
        &mut self,
        piece: i32,
        pose: &Arc<ShipPose>,
        broken: &[i32],
        props: &[PropState],
        stood: bool,
    ) {
        let surfaces = self.faces(piece).borrow().deck();
        if piece == 0 {
            surfaces
                .borrow_mut()
                .honour(pose, Some(broken), Some(props), stood);
            return;
        }

        assert!(!stood, "a piece stands all its crates");
        let own = pose.of_piece(piece);
        let same =
            matches!(self.posed_from.get(&piece), Some(Some(from)) if Arc::ptr_eq(from, &own));
        if !same {
            self.posed_from.insert(piece, Some(Arc::clone(&own)));
            let renumbered = self.renumbered(piece, &own);
            self.posed.insert(piece, Arc::new(renumbered));
        }

        // The pieces' stretches read once, not once a crate (PieceAt).
        let spans = self.walked(&own.standing);
        let aboard: Vec<PropState> = props
            .iter()
            .filter(|crate_| Self::piece_in(&own.standing, &spans, crate_.pos.x) == piece)
            .cloned()
            .collect();
        let gone = self.gone(piece, broken);
        let posed = Arc::clone(&self.posed[&piece]);
        surfaces
            .borrow_mut()
            .honour(&posed, Some(&gone), Some(&aboard), false);
    }

    /// One crate as it moves, as Honour() stands it with the rest.
    pub fn stand(&mut self, piece: i32, pose: &Arc<ShipPose>, crate_: &PropState) {
        let surfaces = self.faces(piece).borrow().deck();
        let on = piece == 0 || self.piece_at(&pose.of_piece(piece).standing, crate_.pos.x) == piece;
        let mut surfaces = surfaces.borrow_mut();
        if on {
            surfaces.stands.stand(crate_);
        } else {
            surfaces.stands.take(crate_.prop);
        }
    }

    /// Her broken railings in the piece's numbers, made again only when they change.
    pub fn gone(&mut self, piece: i32, broken: &[i32]) -> Vec<i32> {
        if piece == 0 {
            return broken.to_vec();
        }

        if self.gone.contains_key(&piece) && self.gone_from[&piece] == broken {
            return self.gone[&piece].clone();
        }

        // A copy, so a caller's list edited in place is not the one compared.
        self.gone_from.insert(piece, broken.to_vec());
        let own = self.own(piece, broken);
        self.gone.insert(piece, own.clone());
        own
    }

    /// Rail() the other way.
    fn own(&mut self, piece: i32, hers: &[i32]) -> Vec<i32> {
        self.layout(piece);
        let rails = &self.rails[&piece];
        let mut own = Vec::new();
        if hers.is_empty() {
            return own;
        }

        // Marked once: a broken hull's failed railings run to hundreds, every tick.
        let mut marked = vec![0u8; self.layout.railings.len()];
        for &railing in hers {
            if railing >= 0 && (railing as usize) < marked.len() {
                marked[railing as usize] = 1;
            }
        }

        for (railing, &of_hers) in rails.iter().enumerate() {
            if marked[of_hers as usize] == 1 {
                own.push(railing as i32);
            }
        }

        own
    }

    fn renumbered(&mut self, piece: i32, pose: &ShipPose) -> ShipPose {
        let mut made = ShipPose::new(pose.sink, pose.trim_deg, pose.heel_deg, pose.transform);
        made.levels = pose.levels.clone();
        made.pockets = pose.pockets.clone();
        made.cells = pose.cells.clone();
        pose.share_fronts(&mut made);
        made.lit = pose.lit.clone();
        made.doors_shut = pose.doors_shut.clone();
        made.opened = pose.opened.clone();
        made.lifts = pose.lifts.clone();
        made.falls = pose.falls.clone();
        made.felled = pose.felled.clone();
        made.collapsed = pose.collapsed.clone();
        made.collapsing = pose.collapsing.clone();
        made.standing = pose.standing.clone();
        made.broken_railings = self.own(piece, &pose.broken_railings);
        made
    }

    /// -1 between two pieces, past their torn ends.
    pub fn piece_at(&self, standing: &[i32], x: f64) -> i32 {
        if standing.len() == 1 {
            return standing[0];
        }

        for &piece in standing {
            let span = self.walked_of(piece);
            if x >= span.x && x <= span.y {
                return piece;
            }
        }

        -1
    }

    /// For asking PieceIn() of many points under one pose.
    pub fn walked(&self, standing: &[i32]) -> Vec<Vec2> {
        standing
            .iter()
            .map(|&piece| self.walked_of(piece))
            .collect()
    }

    pub fn piece_in(standing: &[i32], spans: &[Vec2], x: f64) -> i32 {
        if standing.len() == 1 {
            return standing[0];
        }

        for (at, &piece) in standing.iter().enumerate() {
            let span = spans[at];
            if x >= span.x && x <= span.y {
                return piece;
            }
        }

        -1
    }

    pub fn on_piece(&self, area: Rect2, piece: i32) -> Rect2 {
        let span = self.walked_of(piece);
        Self::cut_area(area, span.x, span.y, false)
    }

    /// Its span less the tear at every end that is a cut.
    fn walked_of(&self, piece: i32) -> Vec2 {
        let span = self.schedule.span_of(piece);
        let low = span.x
            + if PieceStructure::cuts(span.x, self.ends) {
                self.tear
            } else {
                f64::NEG_INFINITY
            };
        let high = span.y
            - if PieceStructure::cuts(span.y, self.ends) {
                self.tear
            } else {
                f64::NEG_INFINITY
            };
        Vec2::new(low, high)
    }

    /// Through the world; its fall measured on from the same height.
    pub fn carry(player: &mut PlayerState, from: i32, to: i32, pose: &Arc<ShipPose>) {
        let leaving = pose.of_piece(from).transform;
        let arriving = pose.of_piece(to).transform.affine_inverse();
        let turn: Basis = arriving.basis * leaving.basis;
        let was = player.pos.y;
        player.pos = arriving * (leaving * player.pos);
        player.fall_from += player.pos.y - was;
        player.vel = turn * player.vel;
        player.held_vel = turn * player.held_vel;
        player.climb_to = arriving * (leaving * player.climb_to);
        player.piece = to;
    }

    /// Seats on other pieces carried into this one's space, on no surface of it.
    pub fn seen_from(snapshot: &Arc<Snapshot>, piece: i32, pose: &Arc<ShipPose>) -> Arc<Snapshot> {
        if pose.pieces.is_empty() {
            return Arc::clone(snapshot);
        }

        let into = pose.of_piece(piece).transform.affine_inverse();
        let Some(SnapValue::Records(all)) = snapshot.get("seats") else {
            panic!("a snapshot's seats are records");
        };
        let mut seats = Vec::with_capacity(all.len());
        for entry in all.iter() {
            let Some(&SnapValue::Int(on)) = entry.get("piece") else {
                panic!("a seat's piece is a number");
            };
            if on == piece {
                seats.push(Arc::clone(entry));
                continue;
            }

            let mut made: Snapshot = (**entry).clone();
            let from = pose.of_piece(on).transform;
            let turn = into.basis * from.basis;
            for key in Self::SEAT_POINTS {
                let point = into * (from * Self::point(entry, key));
                made.insert(key.to_string(), SnapValue::Vec3(point));
            }

            for key in Self::SEAT_SPEEDS {
                let speed = turn * Self::point(entry, key);
                made.insert(key.to_string(), SnapValue::Vec3(speed));
            }

            made.insert("surface".to_string(), SnapValue::Int(Surfaces::NONE));
            seats.push(Arc::new(made));
        }

        let mut seen: Snapshot = (**snapshot).clone();
        seen.insert("seats".to_string(), SnapValue::Records(Arc::new(seats)));
        Arc::new(seen)
    }

    fn point(entry: &Snapshot, key: &str) -> Vec3 {
        match entry.get(key) {
            Some(SnapValue::Vec3(point)) => *point,
            _ => panic!("a seat's {key} is a point"),
        }
    }

    /// Decks torn back `tear` m from a cut end; `exact` keeps areas within the span bit for bit.
    pub fn cut(
        layout: &Arc<ShipLayout>,
        structure: Option<&Arc<ShipStructure>>,
        span: Vec2,
        ends: Vec2,
        tear: f64,
        rails: &mut Vec<i32>,
        exact: bool,
    ) -> Arc<ShipLayout> {
        let low = if PieceStructure::cuts(span.x, ends) {
            span.x + tear
        } else {
            f64::NEG_INFINITY
        };
        let high = if PieceStructure::cuts(span.y, ends) {
            span.y - tear
        } else {
            f64::INFINITY
        };
        let mut made = ShipLayout {
            resource_name: layout.resource_name.clone(),
            freeboard: layout.freeboard,
            deck_thickness: layout.deck_thickness,
            min_seats: layout.min_seats,
            max_seats: layout.max_seats,
            dressed: layout.dressed,
            white_above: layout.white_above,
            spawns: layout.spawns.clone(),
            props: layout.props.clone(),
            lifts: layout.lifts.clone(),
            structure: structure.cloned(),
            torn: [low.is_finite(), high.is_finite()],
            ..ShipLayout::default()
        };
        let mut kept = Vec::with_capacity(layout.platforms.len());
        for platform in &layout.platforms {
            let area = Self::cut_area(platform.area, low, high, exact);
            if area.size.x > Self::SLIVER {
                kept.push(made.platforms.len() as i32);
                let mut piece = platform.copy();
                piece.area = area;
                made.platforms.push(piece);
            } else {
                kept.push(-1);
            }
        }

        for ramp in &layout.ramps {
            let area = Self::cut_area(ramp.area, low, high, exact);
            if area.size.x <= Self::SLIVER {
                continue;
            }

            let mut piece = ramp.copy();
            piece.area = area;
            if ramp.axis == RampAxis::X && !(exact && area == ramp.area) {
                piece.start_height = ramp.height_at(area.position.x, area.position.y);
                piece.end_height = ramp.height_at(area.end().x, area.position.y);
            }

            made.ramps.push(piece);
        }

        for blocker in &layout.blockers {
            if blocker.shape == BlockerShape::Cylinder {
                if blocker.centre.x >= low && blocker.centre.x <= high {
                    made.blockers.push(blocker.clone());
                }

                continue;
            }

            let area = Self::cut_area(blocker.area, low, high, exact);
            if area.size.x > Self::SLIVER {
                let mut piece = blocker.copy();
                piece.area = area;
                made.blockers.push(piece);
            }
        }

        for stow in &layout.stows {
            let area = Self::cut_area(stow.area, low, high, exact);
            if area.size.x > Self::SLIVER {
                let mut piece = stow.copy();
                piece.area = area;
                made.stows.push(piece);
            }
        }

        for (index, railing) in layout.railings.iter().enumerate() {
            if let Some((on, from, to)) =
                Self::cut_edge(railing.platform, railing.from, railing.to, &kept, low, high)
            {
                let mut piece = railing.copy();
                piece.platform = on;
                piece.from = from;
                piece.to = to;
                made.railings.push(piece);
                rails.push(index as i32);
            }
        }

        for ladder in &layout.ladders {
            if let Some((on, from, to)) =
                Self::cut_edge(ladder.platform, ladder.from, ladder.to, &kept, low, high)
            {
                let mut piece = ladder.copy();
                piece.platform = on;
                piece.from = from;
                piece.to = to;
                made.ladders.push(piece);
            }
        }

        for room in &layout.rooms {
            let area = Self::cut_area(room.area, low, high, exact);
            if area.size.x > Self::SLIVER {
                let mut piece = room.copy();
                piece.area = area;
                made.rooms.push(piece);
            }
        }

        Arc::new(made)
    }

    fn cut_area(area: Rect2, low: f64, high: f64, exact: bool) -> Rect2 {
        if exact && area.position.x >= low && area.end().x <= high {
            return area;
        }

        let from = SimMath::max(area.position.x, low);
        let to = SimMath::min(area.end().x, high);
        Rect2::from_xywh(
            from,
            area.position.y,
            SimMath::max(to - from, 0.0),
            area.size.y,
        )
    }

    /// None where its platform or its whole run is gone.
    fn cut_edge(
        edge_platform: i32,
        edge_from: Vec2,
        edge_to: Vec2,
        kept: &[i32],
        low: f64,
        high: f64,
    ) -> Option<(i32, Vec2, Vec2)> {
        let platform = kept[edge_platform as usize];
        let mut from = edge_from;
        let mut to = edge_to;
        if platform == -1 {
            return None;
        }

        if from.x == to.x {
            if from.x < low || from.x > high {
                return None;
            }
        } else {
            let start = SimMath::clamp(SimMath::min(from.x, to.x), low, high);
            let end = SimMath::clamp(SimMath::max(from.x, to.x), low, high);
            if end - start <= Self::SLIVER {
                return None;
            }

            let forward = to.x > from.x;

            // As Godot's Vector2 holds them: a cut's x is no 32-bit float (Vec2.Held).
            from = Vec2::new(if forward { start } else { end }, from.y).held();
            to = Vec2::new(if forward { end } else { start }, to.y).held();
        }

        Some((platform, from, to))
    }
}
