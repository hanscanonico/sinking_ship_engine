//! Her pieces as a match stands on them (§5b.3, "Pieces"; D6, SH33): one per piece of her the
//! schedule has (SinkSchedule.PieceCount) — the whole ship first, her own layout and Surfaces;
//! each piece she breaks into her layout cut to its stretch (Cut), its decks torn back tear
//! metres from every cut (SeaPhysics), so a body at a torn end falls. A piece's space is her
//! ship space, set in the world by the piece's own pose (ShipPose.OfPiece): a body lives in the
//! space of the piece under it, and one that leaves its piece's stretch in the air or the sea
//! and is over another piece's is carried across through the world (Carry). Each piece is asked
//! as the whole ship is — its Faces, its Surfaces per frame, the one door to every spatial
//! question on it (D13) — built the first time it is. A piece's layout numbers its railings and
//! ladders its own way: Rail() turns one of its railings into hers.
//!
//! Ported from the C# `Pieces.cs`.

use crate::basis::Basis;
use crate::faces::Faces;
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

/// A piece's layout cut from hers, and the railing of hers each of its railings is.
#[derive(Clone, Debug)]
struct CutPiece {
    pub layout: Arc<ShipLayout>,
    pub rails: Vec<i32>,
}

impl CutPiece {
    pub fn new(layout: Arc<ShipLayout>, rails: Vec<i32>) -> Self {
        CutPiece { layout, rails }
    }
}

/// Her pieces as a match stands on them (§5b.3, "Pieces"; D6, SH33): one per piece of her the schedule has (SinkSchedule.PieceCount) — the whole ship first, her own layout and Surfaces; each piece she breaks into her layout cut to its stretch (Cut), its decks torn back tear metres from every cut (SeaPhysics), so a body at a torn end falls. A piece's space is her ship space, set in the world by the piece's own pose (ShipPose.OfPiece): a body lives in the space of the piece under it, and one that leaves its piece's stretch in the air or the sea and is over another piece's is carried across through the world (Carry). Each piece is asked as the whole ship is — its Faces, its Surfaces per frame, the one door to every spatial question on it (D13) — built the first time it is. A piece's layout numbers its railings and ladders its own way: Rail() turns one of its railings into hers.
pub struct Pieces {
    layout: Arc<ShipLayout>,
    schedule: Arc<SinkSchedule>,
    keep_deg: f64,
    turns: bool,
    tear: f64,
    /// Her own span along her; per piece built so far, its layout, Faces and the railings of hers each of its railings is.
    ends: Vec2,
    layouts: IndexMap<i32, Arc<ShipLayout>>,
    faces: IndexMap<i32, Shared<Faces>>,
    rails: IndexMap<i32, Vec<i32>>,
    /// Per piece, the last pose honoured and the same with its failed railings numbered among the piece's (Renumbered).
    posed_from: IndexMap<i32, Option<Arc<ShipPose>>>,
    posed: IndexMap<i32, Arc<ShipPose>>,
    /// Per piece, the railings of hers the match had broken when it last numbered them among its own, and those numbers (Gone).
    gone_from: IndexMap<i32, Vec<i32>>,
    gone: IndexMap<i32, Vec<i32>>,
    /// Where each piece's layout, solids and frames are kept for every reader of the match (ShapeStock); none for pieces of their own.
    stock: Option<Arc<ShapeStock>>,
}

impl Pieces {
    /// A stretch narrower than this, in metres, is none.
    pub const SLIVER: f64 = 1e-6;

    /// A seat's entry's points and its speeds, by key: what SeenFrom carries into a piece's space, in this order. Never changed.
    const SEAT_POINTS: [&'static str; 2] = ["pos", "climb_to"];
    const SEAT_SPEEDS: [&'static str; 2] = ["vel", "held_vel"];

    /// The pieces of a layout a schedule has, the whole ship's faces given; each piece's faces keeping to keepDeg and turning as turns says (Faces), its decks torn back as the sea's constants say (the Godot game reads its data's), its shapes kept in a stock when given.
    /// C# defaults: stock = null.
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

    /// How many pieces of her there are, whole ship first.
    pub fn count(&self) -> i32 {
        self.schedule.piece_count()
    }

    /// A piece's layout: hers cut to its stretch.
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

    /// A piece's layout cut from hers, and the railing of hers each of its railings is.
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

    /// A piece's layout as it is drawn: Layout's, but for each area wholly within its stretch kept as hers to the bit (Cut, exact), so its fittings away from its cuts are hers exactly and drawn with her meshes. Made anew each time; the match never reads it.
    pub fn drawn(&self, piece: i32) -> Arc<ShipLayout> {
        let structure = self.schedule.structure_of(piece);
        Self::cut(
            &self.layout,
            Some(&structure),
            self.schedule.span_of(piece),
            self.ends,
            self.tear,
            &mut Vec::new(),
            true,
        )
    }

    /// A piece's faces (Faces), its decks' frame its layout's own Surfaces.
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

    /// Takes faces, built over Layout(piece), as a piece's, unless its own are built: whether it took them.
    pub fn adopt(&mut self, piece: i32, faces: &Shared<Faces>) -> bool {
        if self.faces.contains_key(&piece) {
            return false;
        }

        self.layout(piece);
        self.faces.insert(piece, faces.clone());
        true
    }

    /// The railing of hers that a railing of a piece's layout is.
    pub fn rail(&mut self, piece: i32, railing: i32) -> i32 {
        self.layout(piece);
        let rails = &self.rails[&piece];
        if rails.is_empty() {
            railing
        } else {
            rails[railing as usize]
        }
    }

    /// Stands a piece's decks' Surfaces as a pose — the whole ship's, or the piece's own — has it at its tick (Surfaces.Honour): the piece's pose, its railings failed and those of hers broken by the match among its own numbers, and of the crates of the props those over its stretch. The whole ship, piece 0, may be handed only the crates changed since it last stood them, stood (Surfaces.Honour).
    /// C# defaults: stood = false.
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

    /// Stands a crate alone on a piece's decks' Surfaces as Honour() stands it with the rest under a pose: there while it is over the piece's stretch — the whole ship takes every crate — and loose and solid. Told of one crate as it moves.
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

    /// The railings of a piece's layout that are among hers broken, by its own numbers: the list it last made while the same railings are broken, made again only when they change. Hers as they are for the whole ship.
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

    /// The railings of a piece's layout that are among some of hers, by its own numbers: Rail() the other way.
    fn own(&mut self, piece: i32, hers: &[i32]) -> Vec<i32> {
        self.layout(piece);
        let rails = &self.rails[&piece];
        let mut own = Vec::new();
        if hers.is_empty() {
            return own;
        }

        // Hers marked once: a broken hull's failed railings run to hundreds, each piece's to
        // hundreds more, every tick.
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

    /// A pose, a piece's, with its failed railings numbered among the piece's own: what the piece's Surfaces honours, one for each pose it is handed.
    fn renumbered(&mut self, piece: i32, pose: &ShipPose) -> ShipPose {
        let mut made = ShipPose::new(pose.sink, pose.trim_deg, pose.heel_deg, pose.transform);
        made.levels = pose.levels.clone();
        made.pockets = pose.pockets.clone();
        made.cells = pose.cells.clone();
        pose.share_fronts(&mut made);
        made.lit = pose.lit.clone();
        made.doors_shut = pose.doors_shut.clone();
        made.opened = pose.opened.clone();
        made.falls = pose.falls.clone();
        made.felled = pose.felled.clone();
        made.collapsed = pose.collapsed.clone();
        made.collapsing = pose.collapsing.clone();
        made.standing = pose.standing.clone();
        made.broken_railings = self.own(piece, &pose.broken_railings);
        made
    }

    /// Of the pieces she is in, aft to fore, the one whose stretch holds an x along her, past its torn ends; -1 where none does: between two of them.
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

    /// The stretches PieceAt() reads of the pieces standing, in their order: for asking it of many points under one pose (PieceIn).
    pub fn walked(&self, standing: &[i32]) -> Vec<Vec2> {
        standing
            .iter()
            .map(|&piece| self.walked_of(piece))
            .collect()
    }

    /// PieceAt() of an x among the pieces standing, their stretches spans (Walked).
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

    /// The part of an area (x/z) on a piece: cut to the stretch a body stands on (PieceAt), as the piece's layout cuts her rooms — all of it while she is whole.
    pub fn on_piece(&self, area: Rect2, piece: i32) -> Rect2 {
        let span = self.walked_of(piece);
        Self::cut_area(area, span.x, span.y, false)
    }

    /// The stretch of a piece a body stands on: its span less the tear at every end of it that is a cut.
    fn walked_of(&self, piece: i32) -> Vec2 {
        let span = self.schedule.span_of(piece);
        let low = span.x
            + if span.x > self.ends.x + Self::SLIVER {
                self.tear
            } else {
                f64::NEG_INFINITY
            };
        let high = span.y
            - if span.y < self.ends.y - Self::SLIVER {
                self.tear
            } else {
                f64::NEG_INFINITY
            };
        Vec2::new(low, high)
    }

    /// Carries a player, in a piece's space, into another's under a pose — the whole ship's: through the world, its points and velocities turned from one piece's pose to the other's, its fall measured on from the same height.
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

    /// A snapshot with every seat's points in a piece's space, under a pose — the whole ship's: a seat on another piece carried there through the world, as it stands now, on no surface of this one. Itself while she is whole.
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

    /// A seat's point or speed by its key.
    fn point(entry: &Snapshot, key: &str) -> Vec3 {
        match entry.get(key) {
            Some(SnapValue::Vec3(point)) => *point,
            _ => panic!("a seat's {key} is a point"),
        }
    }

    /// A layout cut to a span along her, its structure the piece's (PieceStructure): every platform, ramp, wall and room cut at the span's ends and every deck torn back tear metres from an end that is a cut — not one of hers, ends — a stair cut keeping its slope; railings and ladders cut with their decks, each numbered among the piece's, rails filled with the railing of hers each is; a round blocker kept where its middle stands. Her crates and spawns all kept, numbered as hers. Exact keeps an area that lies wholly within the span as it was, where the Godot game, and so the match, works its numbers again (Drawn).
    /// C# defaults: exact = false.
    pub fn cut(
        layout: &Arc<ShipLayout>,
        structure: Option<&Arc<ShipStructure>>,
        span: Vec2,
        ends: Vec2,
        tear: f64,
        rails: &mut Vec<i32>,
        exact: bool,
    ) -> Arc<ShipLayout> {
        let low = if span.x > ends.x + Self::SLIVER {
            span.x + tear
        } else {
            f64::NEG_INFINITY
        };
        let high = if span.y < ends.y - Self::SLIVER {
            span.y - tear
        } else {
            f64::INFINITY
        };
        let mut made = ShipLayout {
            freeboard: layout.freeboard,
            deck_thickness: layout.deck_thickness,
            min_seats: layout.min_seats,
            max_seats: layout.max_seats,
            dressed: layout.dressed,
            white_above: layout.white_above,
            spawns: layout.spawns.clone(),
            props: layout.props.clone(),
            structure: structure.cloned(),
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

    /// An area (x/z) cut to run from a low to a high along her: its width none where nothing of it lies there; with exact, the very area where it lies all within them.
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

    /// A railing or a ladder — its platform, from and to — cut to run from a low to a high along her, on its platform as kept numbers the piece's: its platform, from and to there; none where its platform or its whole run is gone.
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
