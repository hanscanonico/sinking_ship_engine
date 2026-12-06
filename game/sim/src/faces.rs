//! Every face of the ship's boxes as a surface (§5b.3, D6, D8, SH32): the tops and undersides
//! of her decks, both sides of every wall and blocker, and the outside of her hull. Every face
//! in the data is square to one of her axes, so "up in the ship" is the axis nearest the
//! world's up, and the match moves along it: in that axis's frame — its up the frame's y, its
//! plane the frame's x/z — the faces turned up are floors, the faces turned down ceilings, the
//! rest walls, and a doorway in a face now a floor is a hole. Each frame's ship is a layout of
//! her solids as boxes, its floors slabs over them, asked through a Surfaces of its own — the
//! same door, its searches run along that axis. Her own layout is the frame of her decks,
//! unchanged. Stairs are floors only there, and railings, ladders and crates stand only there.
//! The watertight doors she shuts at the hit stand in every other frame as they do on her decks
//! (DoorLeaves): each leaf a box as far across its doorway as the pose has it, none once it has
//! given way. The frame changes only once the floor it has tilts past brace_holds_to — the top
//! of the band where nobody walks (BrawlRules) — and then to the axis nearest up: a ship
//! lolling at 45° does not flip a match between two frames, and a brace holds where it is
//! through the band.
//!
//! Ported from the C# `Faces.cs`. A Faces given a stock shares its solids and doors with the
//! one kept there (C#'s `built._solids`): here they are `Arc`s, the stock keeping them alone
//! rather than a whole Faces.

use crate::aabb::Aabb;
use crate::basis::Basis;
use crate::door_leaves::DoorLeaves;
use crate::player_state::PlayerState;
use crate::rect2::Rect2;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_blocker::{BlockerShape, ShipBlocker};
use crate::ship_layout::ShipLayout;
use crate::ship_platform::ShipPlatform;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::sinking::hull_section::HullSection;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::snapshot_field::{SnapValue, Snapshot};
use crate::surfaces::Surfaces;
use crate::transform3d::Transform3D;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// Which of her directions points up: her deck (upright), her keel (upside down), her starboard or port side (on her beam ends), her bow or her stern (on end).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Up {
    #[default]
    Deck = 0,
    Keel = 1,
    Starboard = 2,
    Port = 3,
    Bow = 4,
    Stern = 5,
}

impl Up {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 6;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Up> {
        match value {
            0 => Some(Up::Deck),
            1 => Some(Up::Keel),
            2 => Some(Up::Starboard),
            3 => Some(Up::Port),
            4 => Some(Up::Bow),
            5 => Some(Up::Stern),
            _ => None,
        }
    }
}

/// A frame as it is built: its layout and the Surfaces built over it.
pub struct Frame {
    pub layout: Arc<ShipLayout>,
    pub surfaces: Shared<Surfaces>,
}

impl Frame {
    pub fn new(layout: Arc<ShipLayout>, surfaces: Shared<Surfaces>) -> Self {
        Frame { layout, surfaces }
    }
}

/// What a Faces kept in a stock shares with every Faces of that piece (C#'s `built._solids`,
/// `built._doors`): her solids as boxes and her watertight doors.
struct Solids {
    solids: Arc<Vec<Aabb>>,
    doors: Arc<Vec<ShipOpening>>,
}

/// Every face of the ship's boxes as a surface (§5b.3, D6, D8, SH32): the tops and undersides of her decks, both sides of every wall and blocker, and the outside of her hull. Every face in the data is square to one of her axes, so "up in the ship" is the axis nearest the world's up, and the match moves along it: in that axis's frame — its up the frame's y, its plane the frame's x/z — the faces turned up are floors, the faces turned down ceilings, the rest walls, and a doorway in a face now a floor is a hole. Each frame's ship is a layout of her solids as boxes, its floors slabs over them, asked through a Surfaces of its own — the same door, its searches run along that axis. Her own layout is the frame of her decks, unchanged. Stairs are floors only there, and railings, ladders and crates stand only there. The watertight doors she shuts at the hit stand in every other frame as they do on her decks (DoorLeaves): each leaf a box as far across its doorway as the pose has it, none once it has given way. The frame changes only once the floor it has tilts past brace_holds_to — the top of the band where nobody walks (BrawlRules) — and then to the axis nearest up: a ship lolling at 45° does not flip a match between two frames, and a brace holds where it is through the band.
pub struct Faces {
    layout: Arc<ShipLayout>,
    deck: Shared<Surfaces>,
    /// The tilt a frame's floor keeps it to, in degrees (BrawlRules.brace_holds_to), and whether a match turns from her decks at all (SeaPhysics.capsized_movement).
    keep_deg: f64,
    turns: bool,
    /// Her solids in ship space, as boxes: her decks as slabs, her blockers and her hull's plates.
    solids: Arc<Vec<Aabb>>,
    /// The watertight doors the ship shuts at the hit, in her structure's order.
    doors: Arc<Vec<ShipOpening>>,
    /// Per frame, built the first time it is asked for: its Surfaces and its layout, built again when a leaf has moved, and how far each door was shut in them; its cells.
    surfaces: IndexMap<i32, Shared<Surfaces>>,
    layouts: IndexMap<i32, Arc<ShipLayout>>,
    shut: IndexMap<i32, Vec<f64>>,
    cells: IndexMap<i32, Arc<CellMap>>,
    /// The stock its solids and frames are kept in for every reader of the match, and the piece of her it is (ShapeStock); none for faces of their own.
    stock: Option<Arc<ShapeStock>>,
    piece: i32,
}

impl Faces {
    /// How many ways up there are.
    pub const UP_COUNT: i32 = 6;

    /// Her hull's outside, as boxes cut from her sections (est.): bands this tall up her side from her keel to her deck edge, each a plate this thick inside her shell; the deck edge is the highest outline point within EdgeShare of her widest; bands within Same of each other in breadth are one plate.
    pub const BAND: f64 = 0.25;

    pub const PLATE: f64 = 0.1;

    pub const EDGE_SHARE: f64 = 0.95;

    pub const SAME: f64 = 0.05;

    /// A watertight door's leaf, shut across its doorway, as a box this thick.
    pub const LEAF_THICKNESS: f64 = 0.05;

    /// A seat's entry's points and speeds, by key: what FramedSnapshot turns into a frame, in this order. Never changed.
    const SEAT_VECTORS: [&'static str; 4] = ["pos", "vel", "held_vel", "climb_to"];

    /// The faces of a layout, whose own frame the deck answers for, with the watertight doors the ship shuts at the hit. A frame keeps to keepDeg of tilt; without turns a match stands on her decks. Given a stock, its solids and frames are a piece's there, built by whoever asks first.
    /// C# defaults: stock = null, piece = 0.
    pub fn new(
        layout: Arc<ShipLayout>,
        deck: Shared<Surfaces>,
        keep_deg: f64,
        turns: bool,
        stock: Option<Arc<ShapeStock>>,
        piece: i32,
    ) -> Self {
        let built = match &stock {
            Some(stock) => stock.take(&ShapeStock::key("faces", piece), || {
                Self::solids_of(&layout)
            }),
            None => Arc::new(Self::solids_of(&layout)),
        };

        Faces {
            layout,
            deck,
            keep_deg,
            turns,
            solids: Arc::clone(&built.solids),
            doors: Arc::clone(&built.doors),
            surfaces: IndexMap::new(),
            layouts: IndexMap::new(),
            shut: IndexMap::new(),
            cells: IndexMap::new(),
            stock,
            piece,
        }
    }

    /// A layout's solids — her decks as slabs, her blockers, her hull's plates — and the watertight doors she shuts at the hit.
    fn solids_of(layout: &ShipLayout) -> Solids {
        let mut solids = Vec::new();
        let mut doors = Vec::new();
        for platform in &layout.platforms {
            let area = platform.area;
            solids.push(Self::solid(
                Vec3::new(
                    area.position.x,
                    platform.height - layout.deck_thickness,
                    area.position.y,
                ),
                Vec3::new(area.size.x, layout.deck_thickness, area.size.y),
            ));
        }

        for blocker in &layout.blockers {
            let mut area = blocker.area;
            if blocker.shape == BlockerShape::Cylinder {
                area = Rect2::new(
                    blocker.centre - (Vec2::ONE * blocker.radius),
                    Vec2::ONE * blocker.radius * 2.0,
                );
            }

            solids.push(Self::solid(
                Vec3::new(area.position.x, blocker.bottom, area.position.y),
                Vec3::new(area.size.x, blocker.top - blocker.bottom, area.size.y),
            ));
        }

        if let Some(structure) = &layout.structure {
            Self::hull(&mut solids, structure);
            for door in &structure.openings {
                if door.shuts_at_hit {
                    doors.push(door.clone());
                }
            }
        }

        Solids {
            solids: Arc::new(solids),
            doors: Arc::new(doors),
        }
    }

    /// Her decks' own Surfaces, Surfaces(Up.Deck): asked without borrowing these faces to write.
    pub fn deck(&self) -> Shared<Surfaces> {
        self.deck.clone()
    }

    /// The frame a match on her stands in under a pose, having stood in another (UpAfter, as her keep and her stage say).
    pub fn up_at(&self, pose: &ShipPose, current: i32) -> i32 {
        if self.turns {
            Self::up_after(pose, current, self.keep_deg)
        } else {
            current
        }
    }

    /// The frame a match stands in under a pose, having stood in another: that one while its floor is tilted no further than keepDeg from level, else the axis nearest the world's up — ties to the first of Up's order.
    pub fn up_after(pose: &ShipPose, current: i32, keep_deg: f64) -> i32 {
        let world_up = (pose.transform.basis.inverse() * Vec3::UP).normalized();
        if world_up.dot(Self::axis(current)) >= SimMath::cos(SimMath::deg_to_rad(keep_deg)) {
            return current;
        }

        let mut nearest = Up::Deck as i32;
        for up in 0..Self::UP_COUNT {
            if world_up.dot(Self::axis(up)) > world_up.dot(Self::axis(nearest)) {
                nearest = up;
            }
        }

        nearest
    }

    /// Her axis that is a frame's up, in ship space.
    pub fn axis(up: i32) -> Vec3 {
        Self::to_ship(up) * Vec3::UP
    }

    /// The rotation from ship space to a frame's: square to her axes, so a point's numbers are only moved and turned in sign — nothing is rounded.
    pub fn to_frame(up: i32) -> Basis {
        let v = Vec3::new;
        match Up::from_i32(up) {
            Some(Up::Keel) => Self::columns(v(1.0, 0.0, 0.0), v(0.0, -1.0, 0.0), v(0.0, 0.0, -1.0)),
            Some(Up::Starboard) => {
                Self::columns(v(1.0, 0.0, 0.0), v(0.0, 0.0, -1.0), v(0.0, 1.0, 0.0))
            }
            Some(Up::Port) => Self::columns(v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(0.0, -1.0, 0.0)),
            Some(Up::Bow) => Self::columns(v(0.0, 1.0, 0.0), v(-1.0, 0.0, 0.0), v(0.0, 0.0, 1.0)),
            Some(Up::Stern) => Self::columns(v(0.0, -1.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0)),
            _ => Basis::IDENTITY,
        }
    }

    pub fn to_ship(up: i32) -> Basis {
        Self::to_frame(up).transposed()
    }

    /// A pose as a frame reads it: the same ship and water, its points in that frame — its heights along that up, its gravity turned into it, its slope that of the frame's floors. Her funnels' falls stay her decks': their strips are laid on them (FallenFunnels), so no other frame meets one.
    pub fn framed(&mut self, pose: &Arc<ShipPose>, up: i32) -> Arc<ShipPose> {
        if up == Up::Deck as i32 {
            return Arc::clone(pose);
        }

        let mut made = ShipPose::new(
            pose.sink,
            pose.trim_deg,
            pose.heel_deg,
            pose.transform * Transform3D::new(Self::to_ship(up), Vec3::ZERO),
        );
        made.levels = pose.levels.clone();
        made.pockets = pose.pockets.clone();
        if let Some(cells) = &pose.cells {
            let framed = self
                .cells
                .entry(up)
                .or_insert_with(|| cells.framed(Self::to_ship(up)));
            made.cells = Some(Arc::clone(framed));
        }

        pose.share_fronts(&mut made);
        made.front_frame = pose.front_frame * Self::to_ship(up);
        made.lit = pose.lit.clone();
        made.doors_shut = pose.doors_shut.clone();
        made.opened = pose.opened.clone();
        made.collapsed = pose.collapsed.clone();
        made.collapsing = pose.collapsing.clone();
        made.broken_railings = pose.broken_railings.clone();
        made.lurch_warning = pose.lurch_warning;
        made.lurch = pose.lurch;
        Arc::new(made)
    }

    /// The Surfaces of a frame: her own for her decks', else her solids' and the watertight doors' leaves as far across as a pose has them (DoorLeaves.ShutIn) — built again only once a leaf has moved; without a pose, as last built. A jammed door, or one before the hit, the pose has open.
    /// C# defaults: pose = null.
    pub fn surfaces(&mut self, up: i32, pose: Option<&Arc<ShipPose>>) -> Shared<Surfaces> {
        if up == Up::Deck as i32 {
            return self.deck.clone();
        }

        if pose.is_none() {
            if let Some(kept) = self.surfaces.get(&up) {
                return kept.clone();
            }
        }

        let shut = self.shut_of(pose);
        if !self.holds(up, &shut) {
            // A frame is kept in the stock only with every door's leaf at rest, open or shut:
            // one sliding would keep a frame for every tick it slides.
            let (layout, surfaces) = if self.stock.is_some() {
                let made = if Self::at_rest(&shut) {
                    self.stocked(up, &shut)
                } else {
                    Arc::new(self.frame_built(up, &shut))
                };
                let own = Surfaces::new(
                    Arc::clone(&made.layout),
                    None,
                    Some(&made.surfaces.borrow()),
                );
                (Arc::clone(&made.layout), Shared::new(own))
            } else {
                let made = self.frame_built(up, &shut);
                (made.layout, made.surfaces)
            };

            self.shut.insert(up, shut);
            self.layouts.insert(up, layout);
            self.surfaces.insert(up, surfaces);
        }

        self.surfaces[&up].clone()
    }

    /// A frame with each door so far shut as the stock keeps it: taken from it, built there first if none is.
    fn stocked(&self, up: i32, shut: &[f64]) -> Arc<Frame> {
        let stock = self
            .stock
            .as_ref()
            .expect("a stocked frame's faces keep a stock");
        stock.take(&ShapeStock::key_up("frame", self.piece, up, shut), || {
            self.frame_built(up, shut)
        })
    }

    /// Keeps a frame with each door so far shut in the stock, as Surfaces() builds it there: a ShapeWarmer's, ahead of any reader.
    pub fn stock_frame(&self, up: i32, shut: &[f64]) {
        if self.stock.is_some() && Self::at_rest(shut) {
            self.stocked(up, shut);
        }
    }

    /// A frame with each door so far shut, as Surfaces() builds it: its layout and a Surfaces of its own over it — a reader's to keep (Adopt).
    pub fn frame_of(&self, up: i32, shut: &[f64]) -> Frame {
        if self.stock.is_none() || !Self::at_rest(shut) {
            return self.frame_built(up, shut);
        }

        let made = self.stocked(up, shut);
        let own = Surfaces::new(
            Arc::clone(&made.layout),
            None,
            Some(&made.surfaces.borrow()),
        );
        Frame::new(Arc::clone(&made.layout), Shared::new(own))
    }

    /// Takes a layout and a Surfaces (FrameOf) as a frame with each door so far shut, as if Surfaces() had built them.
    pub fn adopt(
        &mut self,
        up: i32,
        shut: &[f64],
        layout: &Arc<ShipLayout>,
        surfaces: &Shared<Surfaces>,
    ) {
        self.shut.insert(up, shut.to_vec());
        self.layouts.insert(up, Arc::clone(layout));
        self.surfaces.insert(up, surfaces.clone());
    }

    /// How far each door was shut in a frame as last built (Surfaces), or none before it is
    /// built; her decks' own frame keeps none.
    pub fn shut_built(&self, up: i32) -> Option<&[f64]> {
        self.shut.get(&up).map(Vec::as_slice)
    }

    /// Whether a frame is built with each door so far shut.
    pub fn holds(&self, up: i32, shut: &[f64]) -> bool {
        self.surfaces.contains_key(&up) && Self::same_shares(&self.shut[&up], shut)
    }

    /// How far each watertight door is shut under a pose (DoorLeaves.ShutIn), as Surfaces() builds a frame's leaves: all open without a pose.
    pub fn shut_of(&self, pose: Option<&Arc<ShipPose>>) -> Vec<f64> {
        self.doors
            .iter()
            .map(|door| match pose {
                None => 0.0,
                Some(pose) => DoorLeaves::shut_in(pose, &door.name),
            })
            .collect()
    }

    /// A frame with each door so far shut: its layout and the Surfaces built over it.
    fn frame_built(&self, up: i32, shut: &[f64]) -> Frame {
        let layout = Arc::new(self.framed_layout(up, shut));
        let rules = Arc::clone(&self.deck.borrow().rules);
        let surfaces = Surfaces::new(Arc::clone(&layout), Some(rules), None);
        Frame::new(layout, Shared::new(surfaces))
    }

    /// Whether every door, so far shut (ShutOf), stands at rest, open or shut: a frame kept in the stock.
    pub fn at_rest(shut: &[f64]) -> bool {
        shut.iter().all(|&share| share == 0.0 || share == 1.0)
    }

    /// Her layout in a frame: her own for her decks', else that of the frame's Surfaces as last built (Surfaces).
    pub fn layout(&mut self, up: i32) -> Arc<ShipLayout> {
        if up == Up::Deck as i32 {
            return Arc::clone(&self.layout);
        }

        self.surfaces(up, None);
        Arc::clone(&self.layouts[&up])
    }

    /// Her layout in a frame, each door so far shut: each solid a box blocker in that frame and its top a slab of a floor over it, then each door's leaf (DoorLeaves.Leaf) a box blocker, there or not — numbered after every solid, so that no surface's number moves with a leaf — and nothing else.
    fn framed_layout(&self, up: i32, shut: &[f64]) -> ShipLayout {
        let mut made = ShipLayout {
            freeboard: self.layout.freeboard,
            deck_thickness: self.layout.deck_thickness,
            min_seats: self.layout.min_seats,
            max_seats: self.layout.max_seats,
            ..ShipLayout::default()
        };
        let turn = Self::to_frame(up);
        for solid in self.solids.iter() {
            let blocker = Self::blocker(turn, *solid);
            made.platforms.push(ShipPlatform {
                area: blocker.area,
                height: blocker.top,
                slab: true,
                ..ShipPlatform::default()
            });
            made.blockers.push(blocker);
        }

        for (door, opening) in self.doors.iter().enumerate() {
            let leaf = DoorLeaves::leaf(opening, shut[door], Self::LEAF_THICKNESS);
            made.blockers
                .push(Self::blocker(turn, Self::solid(leaf.position, leaf.size)));
        }

        made
    }

    /// A box, in ship space, as a box blocker in the frame a turn takes it to.
    fn blocker(turn: Basis, solid: Aabb) -> ShipBlocker {
        // A box's end is the 32-bit sum Godot's AABB has it as (Solid).
        let a = turn * solid.position;
        let b = turn * (solid.position + solid.size).held();
        let low = a.min(b);
        let high = a.max(b);
        ShipBlocker {
            shape: BlockerShape::Box,
            area: Rect2::from_xywh(low.x, low.z, high.x - low.x, high.z - low.z),
            bottom: low.y,
            top: high.y,
            ..ShipBlocker::default()
        }
    }

    /// Moves a player's points from ship space into a frame's.
    pub fn into(player: &mut PlayerState, up: i32) {
        Self::turned(player, Self::to_frame(up));
    }

    /// Moves a player's points from a frame's into ship space.
    pub fn out_of(player: &mut PlayerState, up: i32) {
        Self::turned(player, Self::to_ship(up));
    }

    /// A snapshot with its seats' points in a frame — the one a seat of it stands in (MatchState.UpOf): what a reader that asks that frame's Surfaces about them reads — a bot's view, the HUD's crosshair. Itself on her decks.
    pub fn framed_snapshot(snapshot: &Arc<Snapshot>, up: i32) -> Arc<Snapshot> {
        if up == Up::Deck as i32 {
            return Arc::clone(snapshot);
        }

        let turn = Self::to_frame(up);
        let Some(SnapValue::Records(all)) = snapshot.get("seats") else {
            panic!("a snapshot's seats are records");
        };
        let mut seats = Vec::with_capacity(all.len());
        for entry in all.iter() {
            let mut made: Snapshot = (**entry).clone();
            for key in Self::SEAT_VECTORS {
                let Some(SnapValue::Vec3(point)) = entry.get(key) else {
                    panic!("a seat's {key} is a point");
                };
                made.insert(key.to_string(), SnapValue::Vec3(turn * *point));
            }

            seats.push(Arc::new(made));
        }

        let mut framed: Snapshot = (**snapshot).clone();
        framed.insert("seats".to_string(), SnapValue::Records(Arc::new(seats)));
        Arc::new(framed)
    }

    fn turned(player: &mut PlayerState, turn: Basis) {
        player.pos = turn * player.pos;
        player.vel = turn * player.vel;
        player.held_vel = turn * player.held_vel;
        player.climb_to = turn * player.climb_to;
    }

    /// Her hull's outside from a structure's sections: per section and side, a plate inside her shell for every band up her from her keel to her deck edge, the bands whose breadths stand within Same of the next's run together as one.
    fn hull(solids: &mut Vec<Aabb>, structure: &ShipStructure) {
        for section in &structure.sections {
            let mut low = f64::INFINITY;
            for point in &section.outline {
                low = SimMath::min(low, point.y);
            }

            for side in [-1, 1] {
                let edge = Self::deck_edge(section, side);
                let mut heights = vec![low];
                while heights[heights.len() - 1] < edge {
                    heights.push(SimMath::min(heights[heights.len() - 1] + Self::BAND, edge));
                }

                let shells = section.shells_at(&heights, side);
                let mut from = low;
                let mut inner = f64::INFINITY;
                let mut outer = f64::NEG_INFINITY;
                let mut y = low;
                for band in 0..heights.len() - 1 {
                    let next = heights[band + 1];
                    let at = SimMath::abs(shells[band]);
                    let to = SimMath::abs(shells[band + 1]);
                    if at.is_nan() || to.is_nan() {
                        break;
                    }

                    let band_in = SimMath::min(at, to);
                    let band_out = SimMath::max(at, to);
                    if outer > f64::NEG_INFINITY
                        && (SimMath::abs(band_in - inner) > Self::SAME
                            || SimMath::abs(band_out - outer) > Self::SAME)
                    {
                        Self::plate_of(solids, section, side, [from, y], inner, outer);
                        from = y;
                        inner = band_in;
                        outer = band_out;
                    } else {
                        inner = SimMath::min(inner, band_in);
                        outer = SimMath::max(outer, band_out);
                    }

                    y = next;
                }

                if outer > f64::NEG_INFINITY {
                    Self::plate_of(solids, section, side, [from, y], inner, outer);
                }
            }
        }
    }

    /// A plate of a section's length on a side from a bottom to a top, Plate inside an inner breadth out to an outer.
    fn plate_of(
        solids: &mut Vec<Aabb>,
        section: &HullSection,
        side: i32,
        [bottom, top]: [f64; 2],
        inner: f64,
        outer: f64,
    ) {
        let near = (inner - Self::PLATE) * side as f64;
        let far = outer * side as f64;
        solids.push(Self::solid(
            Vec3::new(
                section.x - (section.length * 0.5),
                bottom,
                SimMath::min(near, far),
            ),
            Vec3::new(section.length, top - bottom, SimMath::abs(far - near)),
        ));
    }

    /// How high a section's deck edge stands on a side: its outline's highest point within EdgeShare of its widest that side.
    fn deck_edge(section: &HullSection, side: i32) -> f64 {
        let side = side as f64;
        let mut widest: f64 = 0.0;
        for point in &section.outline {
            widest = SimMath::max(widest, point.x * side);
        }

        let mut edge = f64::NEG_INFINITY;
        for point in &section.outline {
            if point.x * side >= widest * Self::EDGE_SHARE {
                edge = SimMath::max(edge, point.y);
            }
        }

        edge
    }

    /// A box of hers as Godot's AABB holds it, each number the 32-bit float nearest it: her solids are her own shape, and two that touch must touch in every frame (Vec3.Held).
    fn solid(position: Vec3, size: Vec3) -> Aabb {
        Aabb::new(position.held(), size.held())
    }

    /// The basis whose columns are three vectors: Godot's Basis(x, y, z).
    fn columns(x: Vec3, y: Vec3, z: Vec3) -> Basis {
        Basis::new(x, y, z).transposed()
    }

    /// Whether two lists of shares are the same, number for number.
    fn same_shares(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y)
    }
}
