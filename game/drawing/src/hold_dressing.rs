//! Her working spaces stowed along their walls, the middle left to the sim's bodies (ADR 0046).

use crate::axes;
use crate::fittings::{facing, stand_scaled, way, Coats, Fittings, Kit};
use crate::machinery;
use crate::maths::fnv1a;
use crate::paint::Finish;
use crate::room_dressing::Dressed;
use crate::room_furniture;
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use crate::room_sides::{self, Side};
use crate::stair_steps::{plan_between, UNDER_A_FLOOR};
use crate::way_left::{away, WayLeft};
use glam::{Mat4, Vec3 as GVec3};
use sim::geometry2d::Geometry2D;
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;
use std::collections::BTreeMap;
use std::ops::Range;

pub const CRATE: &str = "stores_crate";
pub const SACK: &str = "mail_sack";
pub const COIL: &str = "rope_coil";
pub const CHAIN: &str = "chain_cable";
pub const BUNDLE: &str = "furled_sail";
pub const STANCHION: &str = "hold_frame";
pub(crate) const BOARD: &str = "stair_riser";
pub const HEAP: &str = "growler_a";
pub const CHAIRS: &str = crate::deck_life::FOLDED.part;
/// Made in tools/models/furnishings.py: hung only where the kit holds them.
pub const CARCASS: &str = "hung_carcass";
pub const MEAT_RAIL: &str = "meat_rail";
/// Made in tools/models/workrooms.py: a sack on its side, coal shot against a wall.
pub const GOODS: &str = "goods_sack";
pub const COAL: &str = "coal_heap";
pub(crate) const BAGGAGE: &str = crate::deck_life::LUGGAGE.part;
const PARTS: [&str; 9] = [
    CRATE, SACK, COIL, CHAIN, BUNDLE, STANCHION, BOARD, HEAP, CHAIRS,
];

/// The models' sizes at their own scale (across, out of the wall, up), in metres.
pub(crate) const CRATE_SIZE: GVec3 = GVec3::new(0.7, 0.7, 0.6);
pub(crate) const SACK_SIZE: GVec3 = GVec3::new(0.26, 0.25, 0.46);
pub(crate) const BUNDLE_SIZE: GVec3 = GVec3::new(1.0, 0.34, 0.28);
/// Its up is over its foot, the growler's waterline.
pub(crate) const HEAP_SIZE: GVec3 = GVec3::new(2.4, 1.78, 0.6);
pub const COAL_SIZE: GVec3 = GVec3::new(2.0, 1.1, 0.7);
pub const GOODS_SIZE: GVec3 = GVec3::new(0.44, 0.74, 0.22);
/// One sack on another settles into it.
const GOODS_RISE: f32 = 0.195;
const GOODS_LEVELS: usize = 4;
pub(crate) const BOARD_THICK: f32 = 0.02;
pub(crate) const STANCHION_SIZE: GVec3 = GVec3::new(0.1, 0.06, 1.0);

/// SHELL_OFF keeps clear of her frames and stringers (`hold_fittings`).
pub(crate) const WALL_OFF: f64 = 0.04;
pub(crate) const SHELL_OFF: f64 = 0.12;

pub(crate) const SIDE_END: f64 = 0.05;
pub const STEP: f64 = 0.1;

/// Before a doorway, or a side with no wall behind it.
pub(crate) const DOORWAY_CLEAR: f64 = 1.3;
pub(crate) const DOORWAY_ASIDE: f64 = 0.4;
/// A side's ends left out of the search for doorways: her walls are at most twice this thick.
pub(crate) const CORNER: f64 = 0.1;
/// How far behind a side's face its wall may lie: a pier at its end stands this proud of it.
pub(crate) const PIER: f64 = 0.2;

pub const STAIR_CLEAR: f64 = 0.6;
/// A stair whose foot stands this far over a room's floor or more is over its deckhead.
pub const STAIR_OVER: f64 = 2.0;
pub(crate) const HOLE_CLEAR: f64 = 0.4;
pub(crate) const RAIL_CLEAR: f64 = 0.25;
pub(crate) const PROP_CLEAR: f64 = 0.4;

pub(crate) const UNDER_DECKHEAD: f64 = 0.1;

pub(crate) const BAY: f64 = 1.25;
pub(crate) const POUND_DEEP: f64 = 0.7;
pub(crate) const POUND_HIGH: f64 = 0.95;
pub(crate) const POUND_BOARDS: usize = 3;
/// Fractions of the pound boards' height.
pub(crate) const ICE_LEAST: f64 = 0.45;
pub(crate) const ICE_MOST: f64 = 0.82;

/// Along the side, out from it, high.
pub(crate) const FISH_BOX: GVec3 = GVec3::new(0.6, 0.4, 0.24);
pub(crate) const BOXES_MOST: usize = 6;
pub(crate) const STACK_HIGHEST: f64 = 1.5;

/// A stack of folded deck chairs leant on a wall (`deck_life::FOLDED`: 0.64 by 0.35 by 1.12 m).
pub(crate) const CHAIRS_SLOT: f64 = 0.7;
pub(crate) const CHAIRS_DEEP: f64 = 0.4;
pub(crate) const CHAIRS_HIGH: f64 = 1.2;
/// A door this near a room's edge in plan is in its wall.
pub(crate) const DOOR_NEAR: f64 = 0.4;
/// A slab this far over the floor roofs the room; lower, it stands in it.
pub(crate) const ROOF_LEAST: f64 = 1.5;
pub(crate) const CARGO_SLOT: f64 = 1.5;
/// Her holds are traced a frame or two at a time: their sides are as short as this.
pub(crate) const CARGO_SHORT: f64 = 1.0;
pub(crate) const CARGO_DEEP: f64 = 0.8;
pub(crate) const CARGO_GAP: f64 = 0.3;
pub(crate) const CARGO_HIGH: f64 = 1.85;
/// A tarpaulin's least height: cargo is stowed under any deckhead that clears it.
pub(crate) const CARGO_LEAST: f64 = 0.9;
/// Taken off a stack lowered to its deckhead, so the sum is surely under it.
const LOWERED: f64 = 0.01;
/// Kept clear before a rack or a bench of hers: where a body stands to use it.
const PIECE_CLEAR: f64 = 0.8;
/// A body's radius, its head and its step over the floor; what it keeps off goods (ADR 0486).
const BODY: f64 = 0.4;
const HEAD: f64 = 1.7;
const KNEE: f64 = 0.35;
const STOW_CLEAR: f64 = 0.5;
/// How far past its room's sides the floor is looked at: through its walls' doorways.
const PAST_DOORWAYS: f64 = 1.0;

/// A rail's hangers reach this far up to the deckhead; a hook's top stands this far over its foot.
pub const RAIL_UNDER: f64 = 0.2;
pub(crate) const HOOK_OVER: f64 = 0.04;
pub const CARCASS_LONG: f64 = 1.26;
pub(crate) const CARCASS_PITCH: f64 = 0.5;
/// Under a deckhead lower than this over the floor no meat is hung.
pub(crate) const MEAT_LEAST: f64 = 2.0;

pub(crate) const COAL_SLOT: f64 = 2.0;
pub(crate) const COAL_SHORT: f64 = 1.2;
pub(crate) const COAL_DEEP: f64 = 1.1;
pub(crate) const COAL_LEAST: f64 = 0.45;
pub(crate) const COAL_MOST: f64 = 0.9;

pub(crate) const SAIL_SLOT: f64 = 2.6;
pub(crate) const SAIL_DEEP: f64 = 0.75;
pub(crate) const SAIL_LONG: f32 = 2.4;

pub(crate) const CAR_SLOT: f64 = 2.4;
pub(crate) const CAR_DEEP: f64 = 0.3;
pub(crate) const CAR_GAP: f64 = 2.2;
pub(crate) const CHOCK: GVec3 = GVec3::new(0.32, 0.22, 0.14);

pub const CHEST: GVec3 = GVec3::new(0.85, 0.45, 0.42);
pub(crate) const CHEST_SLOT: f64 = 0.95;
pub(crate) const CHEST_GAP: f64 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stowage {
    Fish,
    Cargo,
    Bosun,
    Mail,
    Coal,
    Sails,
    Cars,
    Chests,
    Chairs,
    Meat,
}

pub fn stowage(layout: &ShipLayout, room: &ShipRoom, kind: RoomKind) -> Option<Stowage> {
    if room.crawl_space {
        return None;
    }
    let says = |what| room_kinds::says(&room.name, what);
    let liner = crate::ship_looks::of(&layout.resource_name).liner;
    let below = room.floor_height < 0.0;
    match kind {
        RoomKind::Hold => Some(if says(Says::DeckChairs) {
            Stowage::Chairs
        } else if says(Says::Fish) {
            Stowage::Fish
        } else if says(Says::Meat) {
            Stowage::Meat
        } else if says(Says::Coal) {
            Stowage::Coal
        } else if says(Says::Sails) {
            Stowage::Sails
        } else if says(Says::Mail) {
            Stowage::Mail
        } else if says(Says::Bosun) {
            Stowage::Bosun
        } else {
            Stowage::Cargo
        }),
        RoomKind::Service if says(Says::Provisions) => Some(Stowage::Cargo),
        RoomKind::Service if says(Says::Meat) => Some(Stowage::Meat),
        RoomKind::Vehicle => Some(Stowage::Cars),
        RoomKind::Engine if says(Says::Stokehold) => Some(Stowage::Coal),
        RoomKind::Steerage if says(Says::Sails) => Some(Stowage::Sails),
        RoomKind::Berths if below && !liner => Some(Stowage::Chests),
        RoomKind::Saloon | RoomKind::Steerage if below && !liner && says(Says::Mess) => {
            Some(Stowage::Chests)
        }
        _ => None,
    }
}

/// `cut_under` is NaN for none; a heap is cut at the floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub part: &'static str,
    pub place: Mat4,
    pub coats: Coats,
    pub room: usize,
    pub cut_under: f32,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let Some(indoors) = fittings.indoors() else {
        return;
    };
    let leaves: Vec<(Rect2, f64)> = fittings
        .leaves()
        .iter()
        .copied()
        .zip(fittings.leaves_at().iter().copied())
        .collect();
    let layout = fittings.shared();
    let pieces = placements(fittings.survey(), &*indoors, &leaves);
    let mut inside = (usize::MAX, false);
    fittings.keeping_cuts(|fittings| {
        for piece in pieces {
            if inside.0 != piece.room {
                let room = &layout.rooms[piece.room];
                let middle = room.area.get_center();
                inside = (
                    piece.room,
                    fittings.inside(axes::point_of(middle.x, room.floor_height + 1.0, middle.y)),
                );
            }
            if !fittings.kit().has(piece.part) {
                continue;
            }
            fittings.cut_under = piece.cut_under;
            fittings.add_coated(piece.part, piece.place, inside.1, piece.coats);
        }
    });
}

/// Room by room in her rooms' order; her doors' leaves lie open over `leaves`, at their sills.
pub fn placements(
    survey: &crate::survey::Survey,
    indoors: &dyn Fn(GVec3) -> bool,
    leaves: &[(Rect2, f64)],
) -> Vec<Piece> {
    let layout = survey.layout();
    let kinds = survey.kinds();
    let stowed: Vec<(usize, Stowage)> = layout
        .rooms
        .iter()
        .enumerate()
        .filter_map(|(index, room)| stowage(layout, room, kinds[index]).map(|s| (index, s)))
        .collect();
    let mut pieces = Vec::new();
    if stowed.is_empty() {
        return pieces;
    }
    // Her washstands and lockers on the chests' floors, kept clear of.
    let cabin: Vec<(usize, Vec2)> = if stowed.iter().any(|&(_, s)| s == Stowage::Chests) {
        crate::cabin_fittings::placements(
            survey,
            Some(indoors),
            Some(&leaves.iter().map(|l| l.0).collect::<Vec<_>>()),
            Some(&leaves.iter().map(|l| l.1).collect::<Vec<_>>()),
        )
        .into_iter()
        .filter(|placed| {
            let room = &layout.rooms[placed.room];
            !placed.overhead
                && (placed.place.w_axis.y as f64) < room.floor_height + room_sides::HEADROOM
        })
        .map(|placed| {
            let at = placed.place.w_axis;
            (placed.room, Vec2::new(at.x as f64, at.z as f64))
        })
        .collect()
    } else {
        Vec::new()
    };
    let mut fronts: BTreeMap<usize, Vec<Rect2>> = BTreeMap::new();
    for piece in room_furniture::of(layout) {
        if !piece.blocker.name.is_empty() {
            let area = piece.blocker.area;
            let before = Rect2::new(area.position + piece.facing * PIECE_CLEAR, area.size);
            fronts
                .entry(piece.room_index)
                .or_default()
                .push(area.merge(before));
        }
    }
    let mut laid: Vec<(f64, Rect2)> = Vec::new();
    for (index, stowage) in stowed {
        let room = &layout.rooms[index];
        let mut stow = Stow::of(layout, room, index, indoors, leaves);
        let near = room.area.grow(PAST_DOORWAYS + STOW_CLEAR);
        let beside = laid.iter().filter(|(floor, area)| {
            (floor - room.floor_height).abs() < KNEE && area.intersects(near, false)
        });
        stow.laid.extend(beside);
        let others = stow.laid.len();
        stow.taken.extend(fronts.remove(&index).unwrap_or_default());
        if crate::room_dressing::dressed(kinds[index], room) == Some(Dressed::Store) {
            stow.under = crate::room_dressing::SHELF_FOOT;
        }
        for &(_, at) in cabin.iter().filter(|(r, _)| *r == index) {
            stow.taken.push(Rect2::new(at, Vec2::ZERO).grow(0.6));
        }
        stow.stow(stowage, &mut pieces);
        laid.extend_from_slice(&stow.laid[others..]);
    }
    pieces
}

struct Stow<'a> {
    layout: &'a ShipLayout,
    room: &'a ShipRoom,
    index: usize,
    floor: f64,
    sides: Vec<Side>,
    decks: Vec<Rect2>,
    solids: Vec<(Rect2, f64, f64)>,
    /// Slabs that roof it where no deck does (a house on her top deck), with their undersides.
    roofs: Vec<(Rect2, f64)>,
    stairs: Vec<Rect2>,
    rails: Vec<(Vec2, Vec2)>,
    holes: Vec<Rect2>,
    /// The cells of the same hold beside it.
    cells: Vec<Rect2>,
    /// Stretches of its sides, by number, open onto one of them: no doorway, and no wall.
    joints: Vec<(usize, f64, f64)>,
    gaps: Vec<Rect2>,
    leaves: Vec<Rect2>,
    props: Vec<(Vec2, f64)>,
    taken: Vec<Rect2>,
    /// This room's stows and those of the rooms beside it, each over its floor.
    laid: Vec<(f64, Rect2)>,
    left: Option<WayLeft>,
    /// Goods are stowed no higher than this over the floor: under her wall shelves (ADR 0256).
    under: f64,
    indoors: &'a dyn Fn(GVec3) -> bool,
}

impl<'a> Stow<'a> {
    fn of(
        layout: &'a ShipLayout,
        room: &'a ShipRoom,
        index: usize,
        indoors: &'a dyn Fn(GVec3) -> bool,
        leaves: &[(Rect2, f64)],
    ) -> Stow<'a> {
        let floor = room.floor_height;
        let near = room.area.grow(1.0);
        let sides = room_sides::of(layout, room, index, Some(indoors));
        let decks = layout
            .platforms
            .iter()
            .filter(|p| (p.height - floor).abs() < 0.05 && p.area.intersects(near, false))
            .map(|p| p.area)
            .collect();
        let solids = layout
            .blockers
            .iter()
            .map(|b| (crate::room_walls::plan_of(b), b.bottom, b.top))
            .filter(|(area, bottom, top)| {
                *top > floor + 0.02 && *bottom < floor + 3.0 && area.intersects(near, false)
            })
            .collect();
        let roofs = layout
            .blockers
            .iter()
            .filter(|b| {
                b.shape == BlockerShape::Box
                    && !crate::room_walls::is_wall(b)
                    && b.bottom > floor + ROOF_LEAST
                    && b.area.intersects(near, false)
            })
            .map(|b| (b.area, b.bottom))
            .collect();
        let stairs = layout
            .ramps
            .iter()
            .filter_map(|r| {
                let low = r.start_height.min(r.end_height);
                let high = r.start_height.max(r.end_height);
                let area = plan_between(r, floor - UNDER_A_FLOOR, floor + STAIR_OVER)?;
                // Up from or down through this floor, not over its deckhead nor behind walls.
                let meets = low < floor + STAIR_OVER
                    && high > floor - 0.1
                    && area.intersects(room.area, false);
                meets.then(|| area.grow(STAIR_CLEAR))
            })
            .collect();
        let on_floor = |platform: i32| {
            layout
                .platforms
                .get(platform as usize)
                .is_some_and(|p| (p.height - floor).abs() < 0.1)
        };
        let rails = layout
            .railings
            .iter()
            .filter(|r| on_floor(r.platform))
            .map(|r| (r.from, r.to))
            .chain(
                layout
                    .ladders
                    .iter()
                    .filter(|l| on_floor(l.platform))
                    .map(|l| (l.from, l.to)),
            )
            .collect();
        let mut holes = Vec::new();
        if let Some(structure) = &layout.structure {
            for opening in &structure.openings {
                let flat = opening.facing() == 1;
                let at_floor = (opening.centre.y - floor).abs() < 0.3;
                if flat
                    && at_floor
                    && matches!(opening.kind, OpeningKind::Hatch | OpeningKind::Stairwell)
                {
                    let (x, z) = (opening.centre.x, opening.centre.z);
                    let (w, d) = (opening.size.x, opening.size.z);
                    holes.push(Rect2::from_xywh(x - w * 0.5, z - d * 0.5, w, d).grow(HOLE_CLEAR));
                }
            }
        }
        let leaves = leaves
            .iter()
            .filter(|(leaf, at)| (at - floor).abs() < 0.5 && leaf.intersects(near, false))
            .map(|(leaf, _)| leaf.grow(0.1))
            .collect();
        let props = layout
            .props
            .iter()
            .filter(|p| (p.pos.y - floor).abs() < 1.0)
            .map(|p| (Vec2::new(p.pos.x, p.pos.z), p.radius.max(0.3)))
            .collect();
        let named = room_kinds::plain_name(&room.name);
        let cells = layout
            .rooms
            .iter()
            .enumerate()
            .filter(|&(other, cell)| {
                other != index
                    && (cell.floor_height - floor).abs() < 0.05
                    && cell.area.intersects(near, false)
                    && room_kinds::plain_name(&cell.name) == named
            })
            .map(|(_, cell)| cell.area)
            .collect();
        let mut stow = Stow {
            layout,
            room,
            index,
            floor,
            sides,
            decks,
            solids,
            roofs,
            stairs,
            rails,
            holes,
            cells,
            joints: Vec::new(),
            gaps: Vec::new(),
            leaves,
            props,
            taken: Vec::new(),
            laid: Vec::new(),
            left: None,
            under: f64::INFINITY,
            indoors,
        };
        stow.open_sides();
        stow
    }

    /// Its doorways, and its joints: a hold is traced a frame or two at a time.
    fn open_sides(&mut self) {
        let mut gaps = Vec::new();
        let mut joints = Vec::new();
        for (number, side) in self.sides.iter().enumerate() {
            if side.hull {
                continue;
            }
            let count = ((side.length() / STEP).ceil() as usize).max(1);
            let mut open: Option<(f64, bool)> = None;
            for index in 0..=count {
                let along = side.from + side.length() * index as f64 / count as f64;
                // Off the side's ends: at a corner a wall stops where the next one takes over.
                let from = (along - STEP * 0.5).max(side.from + CORNER);
                let to = (along + STEP * 0.5).min(side.to - CORNER).max(from);
                let here = (!side.backed_within(from, to, 0.1, 1.8, PIER)).then(|| {
                    let past = side.plan_at((from + to) * 0.5, -PIER);
                    self.cells.iter().any(|cell| cell.has_point(past))
                });
                if let Some((start, joint)) = open {
                    if index < count && here == Some(joint) {
                        continue;
                    }
                    if joint {
                        joints.push((number, start, along));
                    } else {
                        let (start, end) = (start - DOORWAY_ASIDE, along + DOORWAY_ASIDE);
                        gaps.push(plan(side, start, end, -0.2, DOORWAY_CLEAR));
                    }
                }
                open = here.map(|joint| (along, joint));
            }
        }
        gaps.extend(self.doors());
        self.gaps = gaps;
        self.joints = joints;
    }

    fn joined(&self, number: usize, from: f64, to: f64) -> bool {
        let mut joints = self.joints.iter();
        joints.any(|&(side, start, end)| side == number && from < end && to > start)
    }

    /// Her doors in its walls, her shell's too: a house on deck has a door where no wall is sought.
    fn doors(&self) -> Vec<Rect2> {
        let Some(structure) = &self.layout.structure else {
            return Vec::new();
        };
        let edge = self.room.area.grow(DOOR_NEAR);
        structure
            .openings
            .iter()
            .filter(|opening| {
                let sill = opening.centre.y - opening.size.y * 0.5;
                opening.kind == OpeningKind::Door
                    && opening.facing() != 1
                    && (sill - self.floor).abs() < 0.3
                    && edge.has_point(Vec2::new(opening.centre.x, opening.centre.z))
                    && !self
                        .room
                        .area
                        .grow(-DOOR_NEAR)
                        .has_point(Vec2::new(opening.centre.x, opening.centre.z))
            })
            .map(|opening| {
                let half = opening.size.x.max(opening.size.z) * 0.5 + DOORWAY_ASIDE;
                let (along_x, along_z) = if opening.facing() == 0 {
                    (DOORWAY_CLEAR, half)
                } else {
                    (half, DOORWAY_CLEAR)
                };
                Rect2::from_xywh(
                    opening.centre.x - along_x,
                    opening.centre.z - along_z,
                    along_x * 2.0,
                    along_z * 2.0,
                )
            })
            .collect()
    }

    fn clear(&self, area: Rect2, high: f64) -> bool {
        self.why_not(area, high).is_none()
    }

    /// The floor a body stands on in the room and just past its doorways, `laid` stowed on it.
    fn floor_left(&self) -> WayLeft {
        let (knee, head) = (self.floor + KNEE, self.floor + HEAD);
        let stood = self.laid.iter().map(|&(_, area)| (area, STOW_CLEAR));
        let solids = self.solids.iter();
        let blocks = solids.filter(|(_, bottom, top)| *bottom < head && *top > knee);
        let ramps = self.layout.ramps.iter().filter_map(|ramp| {
            // Its foot is walked onto; under an open one's head a body walks (ADR 0485).
            let over = if ramp.open { head } else { f64::INFINITY };
            let solid = ramp.base() < head;
            let area = solid.then(|| plan_between(ramp, knee, over)).flatten()?;
            Some((Rect2::new(area.position, area.size), BODY))
        });
        let shut: Vec<(Rect2, f64)> = blocks
            .map(|&(area, ..)| (area, BODY))
            .chain(stood)
            .chain(ramps)
            .collect();
        WayLeft::over(self.room.area.grow(PAST_DOORWAYS), |at| {
            self.decks.iter().any(|deck| deck.has_point(at))
                && !shut.iter().any(|&(area, clear)| away(area, at) < clear)
                && !self.rails.iter().any(|&(a, b)| off_line(a, b, at) < BODY)
        })
    }

    /// Whether goods on `area` leave the floor in one part, where it was; they stand if so.
    fn leaves_way(&mut self, area: Rect2) -> bool {
        let mut left = self.left.take().unwrap_or_else(|| self.floor_left());
        let stands = left.take(area, STOW_CLEAR, self.room.area);
        self.left = Some(left);
        if stands {
            self.laid.push((self.floor, area));
        }
        stands
    }

    /// The name of what of hers is in the way, or None.
    fn why_not(&self, area: Rect2, high: f64) -> Option<&'static str> {
        if !self.room.area.grow(0.05).encloses(area) {
            return Some("room");
        }
        let inner = area.grow(-0.02);
        let (x0, y0, x1, y1) = (
            inner.position.x,
            inner.position.y,
            inner.end().x,
            inner.end().y,
        );
        let middle = area.get_center();
        let points = [
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x0, y1),
            Vec2::new(x1, y1),
            middle,
            Vec2::new(middle.x, y0),
            Vec2::new(middle.x, y1),
            Vec2::new(x0, middle.y),
            Vec2::new(x1, middle.y),
        ];
        if !points
            .iter()
            .all(|&p| self.decks.iter().any(|deck| deck.grow(0.01).has_point(p)))
        {
            return Some("deck");
        }
        let top = self.floor + high;
        if self.solids.iter().any(|&(plan, bottom, t)| {
            bottom < top && t > self.floor + 0.02 && plan.intersects(inner, false)
        }) {
            return Some("solid");
        }
        let near = |list: &[Rect2]| list.iter().any(|r| r.intersects(area, false));
        for (list, why) in [
            (&self.stairs, "stair"),
            (&self.holes, "hole"),
            (&self.gaps, "doorway"),
            (&self.leaves, "leaf"),
            (&self.taken, "taken"),
        ] {
            if near(list) {
                return Some(why);
            }
        }
        let railed = area.grow(RAIL_CLEAR);
        if self.rails.iter().any(|&(a, b)| crosses(railed, a, b)) {
            return Some("rail");
        }
        if self
            .props
            .iter()
            .any(|&(at, radius)| away(area, at) < radius + PROP_CLEAR)
        {
            return Some("prop");
        }
        for &p in &points[..5] {
            let deck = self.deckhead(p);
            if deck.is_nan() || deck - self.floor < high + UNDER_DECKHEAD {
                return Some("deckhead");
            }
        }
        // Inside her cells: none of it through her shell.
        for &p in &points[..4] {
            for up in [0.05, high - 0.05] {
                if !(self.indoors)(axes::point_of(p.x, self.floor + up, p.y)) {
                    return Some("shell");
                }
            }
        }
        None
    }

    /// NaN under the sky.
    fn deckhead(&self, at: Vec2) -> f64 {
        let mut lowest = machinery::deckhead(self.layout, at, self.floor);
        for &(area, underside) in &self.roofs {
            if area.has_point(at) && (lowest.is_nan() || underside < lowest) {
                lowest = underside;
            }
        }
        lowest
    }

    /// NaN under the sky.
    fn headroom(&self, at: Vec2) -> f64 {
        let high = self.deckhead(at) - self.floor;
        if high > self.under {
            self.under
        } else {
            high
        }
    }

    fn stow(&mut self, stowage: Stowage, pieces: &mut Vec<Piece>) {
        let sides = self.sides.clone();
        for (number, side) in sides.iter().enumerate() {
            let along_her = side.outward.y != 0.0;
            match stowage {
                Stowage::Fish if along_her => self.pounds(side, number, pieces),
                Stowage::Fish => self.row(
                    side,
                    number,
                    Slots {
                        long: 0.7,
                        deep: 0.85,
                        high: STACK_HIGHEST,
                        gap: 0.1,
                        least: STACK_HIGHEST,
                    },
                    pieces,
                    Self::fish_end,
                ),
                Stowage::Cargo | Stowage::Bosun | Stowage::Mail | Stowage::Meat => {
                    let fill: Fill<'a> = match stowage {
                        Stowage::Bosun => Self::bosun,
                        Stowage::Mail => Self::mail,
                        Stowage::Meat => Self::meat,
                        _ => Self::cargo,
                    };
                    let short = if matches!(stowage, Stowage::Cargo | Stowage::Meat) {
                        CARGO_SHORT
                    } else {
                        CARGO_SLOT
                    };
                    let slots = Slots {
                        long: CARGO_SLOT,
                        deep: CARGO_DEEP,
                        high: CARGO_HIGH,
                        gap: CARGO_GAP,
                        least: CARGO_LEAST,
                    };
                    self.cut_row(side, number, slots, short, pieces, fill);
                }
                Stowage::Coal => {
                    let slots = Slots {
                        long: COAL_SLOT,
                        deep: COAL_DEEP,
                        high: COAL_MOST,
                        gap: 0.4,
                        least: COAL_MOST,
                    };
                    self.cut_row(side, number, slots, COAL_SHORT, pieces, Self::coal);
                }
                Stowage::Chairs => self.row(
                    side,
                    number,
                    Slots {
                        long: CHAIRS_SLOT,
                        deep: CHAIRS_DEEP,
                        high: CHAIRS_HIGH,
                        gap: 0.06,
                        least: CHAIRS_HIGH,
                    },
                    pieces,
                    Self::chairs,
                ),
                Stowage::Sails => self.row(
                    side,
                    number,
                    Slots {
                        long: SAIL_SLOT,
                        deep: SAIL_DEEP,
                        high: 0.9,
                        gap: 0.3,
                        least: 0.9,
                    },
                    pieces,
                    Self::sails,
                ),
                Stowage::Cars if along_her => self.row(
                    side,
                    number,
                    Slots {
                        long: CAR_SLOT,
                        deep: CAR_DEEP,
                        high: 0.35,
                        gap: CAR_GAP,
                        least: 0.35,
                    },
                    pieces,
                    Self::cars,
                ),
                Stowage::Cars => {}
                Stowage::Chests => self.row(
                    side,
                    number,
                    Slots {
                        long: CHEST_SLOT,
                        deep: CHEST.y as f64 + 0.02,
                        high: 0.5,
                        gap: CHEST_GAP,
                        least: 0.5,
                    },
                    pieces,
                    Self::chest,
                ),
            }
        }
    }

    /// A row of slots cut shorter, down to `short`, till the side takes one.
    fn cut_row(
        &mut self,
        side: &Side,
        number: usize,
        slots: Slots,
        short: f64,
        pieces: &mut Vec<Piece>,
        fill: Fill<'a>,
    ) {
        let before = self.taken.len();
        let mut long = (side.length() - SIDE_END * 2.0).clamp(short, slots.long);
        while self.taken.len() == before && long > short - STEP * 0.5 {
            self.row(side, number, Slots { long, ..slots }, pieces, fill);
            long -= STEP;
        }
    }

    fn row(
        &mut self,
        side: &Side,
        number: usize,
        slots: Slots,
        pieces: &mut Vec<Piece>,
        fill: Fill<'a>,
    ) {
        let Slots {
            long,
            deep,
            high,
            gap,
            least,
        } = slots;
        let off = if side.hull { SHELL_OFF } else { WALL_OFF };
        let mut from = side.from + SIDE_END;
        let mut count = 0u64;
        while from + long <= side.to - SIDE_END + 1e-9 {
            let area = plan(side, from, from + long, off, off + deep);
            let under = self.headroom(area.get_center()) - UNDER_DECKHEAD - LOWERED;
            let high = high.min(under.max(least));
            if !self.joined(number, from, from + long)
                && self.clear(area, high)
                && self.leaves_way(area)
            {
                let slot = Slot {
                    side: side.clone(),
                    from,
                    to: from + long,
                    off,
                    deep,
                    headroom: self.headroom(area.get_center()),
                };
                let seed = fnv1a(&[self.index as u64, number as u64, count]);
                fill(self, &slot, seed, pieces);
                self.taken.push(area.grow(gap * 0.5));
                count += 1;
                from += long + gap;
            } else {
                from += STEP;
            }
        }
    }

    fn pounds(&mut self, side: &Side, number: usize, pieces: &mut Vec<Piece>) {
        let off = if side.hull { SHELL_OFF } else { WALL_OFF };
        let mut from = side.from + SIDE_END;
        let mut bays: Vec<(f64, f64)> = Vec::new();
        while from + BAY <= side.to - SIDE_END + 1e-9 {
            let area = plan(side, from, from + BAY, off, off + POUND_DEEP);
            if !self.joined(number, from, from + BAY)
                && self.clear(area, POUND_HIGH)
                && self.leaves_way(area)
            {
                bays.push((from, from + BAY));
                self.taken.push(area);
                from += BAY;
            } else {
                from += STEP;
            }
        }
        let room = self.index;
        let front = off + POUND_DEEP;
        let mut posts: Vec<f64> = Vec::new();
        for (count, &(a, b)) in bays.iter().enumerate() {
            if posts.last().is_none_or(|&last| (last - a).abs() > 1e-6) {
                posts.push(a);
            }
            posts.push(b);
            let seed = fnv1a(&[room as u64, number as u64, count as u64, 7]);
            let board_high = (POUND_HIGH - 0.02 * (POUND_BOARDS - 1) as f64) / POUND_BOARDS as f64;
            for level in 0..POUND_BOARDS {
                let up = level as f64 * (board_high + 0.02);
                pieces.push(board(
                    side,
                    room,
                    a + 0.05..b - 0.05,
                    front,
                    up,
                    board_high,
                    0.04,
                ));
            }
            let inner_from = a + 0.06;
            let inner_to = b - 0.06;
            let headroom = self.headroom(side.plan_at((a + b) * 0.5, off + POUND_DEEP * 0.5));
            match seed % 10 {
                0 | 1 => {
                    let columns = 2;
                    let long = (inner_to - inner_from) / columns as f64;
                    for column in 0..columns {
                        let middle = inner_from + long * (column as f64 + 0.5);
                        let levels = 2 + (seed >> (4 + column)) as usize % 2;
                        boxes(
                            Spot {
                                side,
                                room,
                                middle,
                                off: off + 0.04,
                            },
                            levels,
                            headroom,
                            seed ^ column as u32,
                            pieces,
                        );
                    }
                }
                9 => {}
                _ => {
                    let share = ((seed >> 8) % 1000) as f64 / 1000.0;
                    let fill = ICE_LEAST + (ICE_MOST - ICE_LEAST) * share;
                    pieces.push(heap(
                        Spot {
                            side,
                            room,
                            middle: (inner_from + inner_to) * 0.5,
                            off: off + 0.02,
                        },
                        inner_to - inner_from,
                        POUND_DEEP - 0.08,
                        fill * POUND_HIGH,
                        self.floor,
                        seed,
                        Finish::Ice,
                    ));
                }
            }
        }
        for &at in &posts {
            let headroom = self.headroom(side.plan_at(at, front));
            if headroom.is_nan() {
                continue;
            }
            let middle = point(side, at, front - 0.06, 0.0);
            let (across, inward) = frame(side);
            pieces.push(Piece {
                part: STANCHION,
                place: stand_scaled(
                    middle,
                    across,
                    inward,
                    GVec3::Y,
                    GVec3::new(1.0, 0.09 / STANCHION_SIZE.y, headroom as f32),
                ),
                coats: Coats::default(),
                room,
                cut_under: f32::NAN,
            });
            let start = point(side, at, off, 0.0);
            let scale = GVec3::new(
                POUND_DEEP as f32 - 0.06,
                0.04 / BOARD_THICK,
                POUND_HIGH as f32 - 0.05,
            );
            // Across the pound: its across inward, its face along the side.
            pieces.push(Piece {
                part: BOARD,
                place: stand_scaled(start - across * 0.02, inward, -across, GVec3::Y, scale),
                coats: Coats::default(),
                room,
                cut_under: f32::NAN,
            });
        }
    }

    fn fish_end(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        let room = self.index;
        let middle = (slot.from + slot.to) * 0.5;
        match seed % 6 {
            0 => coils(
                Spot {
                    side: &slot.side,
                    room,
                    middle,
                    off: slot.off + 0.4,
                },
                2 + (seed >> 4) as usize % 2,
                seed,
                Finish::Tarpaulin,
                pieces,
            ),
            1 => pieces.push(heap(
                Spot {
                    side: &slot.side,
                    room,
                    middle,
                    off: slot.off,
                },
                0.68,
                slot.deep - 0.05,
                0.35 + 0.15 * ((seed >> 6) % 3) as f64 / 2.0,
                self.floor,
                seed,
                Finish::Tarpaulin,
            )),
            _ => {
                for row in 0..2 {
                    let levels = 3 + (seed >> (3 + 2 * row)) as usize % (BOXES_MOST - 2);
                    boxes(
                        Spot {
                            side: &slot.side,
                            room,
                            middle,
                            off: slot.off + row as f64 * (FISH_BOX.y as f64 + 0.03),
                        },
                        levels,
                        slot.headroom,
                        seed.rotate_left(5 * row as u32 + 1),
                        pieces,
                    );
                }
            }
        }
    }

    fn cargo(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        match seed % 8 {
            0..=2 => crates(slot, self.index, seed, None, pieces),
            3 => crates(slot, self.index, seed, Some(Finish::Canvas), pieces),
            4 => goods(slot, self.index, seed, pieces),
            5 => tarpaulin(slot, self.index, seed, pieces),
            6 if slot.to - slot.from > CARGO_SLOT - SIDE_END => {
                crates(&slot.half(true), self.index, seed, None, pieces);
                coils(
                    Spot {
                        side: &slot.side,
                        room: self.index,
                        middle: slot.middle() + 0.4,
                        off: slot.off + 0.35,
                    },
                    2,
                    seed,
                    Finish::Canvas,
                    pieces,
                );
            }
            _ => goods(slot, self.index, seed, pieces),
        }
    }

    /// A rail under the deckhead with carcasses on its hooks; one slot in four is cased.
    fn meat(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        if slot.headroom.is_nan() || slot.headroom < MEAT_LEAST || seed % 4 == 3 {
            return crates(slot, self.index, seed, None, pieces);
        }
        let side = &slot.side;
        let (across, inward) = frame(side);
        let off = slot.off + slot.deep * 0.5;
        let rail = slot.headroom - RAIL_UNDER;
        let long = slot.to - slot.from;
        let hung = |part, at, way: GVec3, scale| Piece {
            part,
            place: stand_scaled(at, way, way.cross(GVec3::Y), GVec3::Y, scale),
            coats: Coats::default(),
            room: self.index,
            cut_under: f32::NAN,
        };
        pieces.push(Piece {
            place: stand_scaled(
                point(side, slot.middle(), off, rail),
                across,
                inward,
                GVec3::Y,
                GVec3::new(long as f32, 1.0, 1.0),
            ),
            ..hung(MEAT_RAIL, GVec3::ZERO, across, GVec3::ONE)
        });
        let scale = hung_scale(&self.room.name);
        let count = (long / CARCASS_PITCH).floor() as usize;
        for index in 0..count {
            let wobble = seed.rotate_left(index as u32 * 5 + 2);
            if (wobble >> 7).is_multiple_of(6) {
                continue;
            }
            let along = slot.from + (index as f64 + 0.5) * long / count as f64;
            let way = rotate(across, jitter(wobble, 0.5));
            let at = point(side, along, off, rail + HOOK_OVER);
            pieces.push(hung(CARCASS, at, way, GVec3::ONE * scale));
        }
    }

    fn chairs(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        let (_, inward) = frame(&slot.side);
        pieces.push(Piece {
            part: CHAIRS,
            place: facing(
                point(&slot.side, slot.middle(), slot.off, 0.0),
                rotate(inward, jitter(seed, 0.06)),
                GVec3::Y,
            ),
            coats: Coats::default(),
            room: self.index,
            cut_under: f32::NAN,
        });
    }

    fn bosun(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        match seed % 4 {
            0 => crates(slot, self.index, seed, None, pieces),
            1 => tarpaulin(slot, self.index, seed, pieces),
            _ => {
                coils(
                    Spot {
                        side: &slot.side,
                        room: self.index,
                        middle: slot.middle() - 0.38,
                        off: slot.off + 0.35,
                    },
                    3,
                    seed,
                    Finish::Canvas,
                    pieces,
                );
                coils(
                    Spot {
                        side: &slot.side,
                        room: self.index,
                        middle: slot.middle() + 0.4,
                        off: slot.off + 0.35,
                    },
                    2,
                    seed >> 3,
                    Finish::Tarpaulin,
                    pieces,
                );
            }
        }
    }

    /// Trunks one in three times, else mail in its sacks, or a baggage room's cases.
    fn mail(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        if seed.is_multiple_of(3) {
            crates(slot, self.index, seed, Some(Finish::Leather), pieces);
        } else if room_kinds::says(&self.room.name, Says::Baggage) {
            let (across, _) = frame(&slot.side);
            let way = rotate(across, jitter(seed >> 3, 0.05));
            let off = slot.off + crate::deck_life::LUGGAGE.deep * 0.5 + 0.03;
            pieces.push(Piece {
                part: BAGGAGE,
                place: stand_scaled(
                    point(&slot.side, slot.middle(), off, 0.0),
                    way,
                    way.cross(GVec3::Y),
                    GVec3::Y,
                    GVec3::ONE,
                ),
                coats: Coats::default(),
                room: self.index,
                cut_under: f32::NAN,
            });
        } else {
            sacks(slot, self.index, seed, pieces);
        }
    }

    fn coal(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        let share = ((seed >> 4) % 1000) as f64 / 1000.0;
        let high =
            (COAL_LEAST + (COAL_MOST - COAL_LEAST) * share).min(slot.headroom - UNDER_DECKHEAD);
        let (across, inward) = frame(&slot.side);
        let flip = if seed & 1 == 0 { 1.0 } else { -1.0 };
        let size = GVec3::new((slot.to - slot.from) as f32, slot.deep as f32, high as f32);
        pieces.push(Piece {
            part: COAL,
            place: stand_scaled(
                point(&slot.side, slot.middle(), slot.off, 0.0),
                across * flip,
                inward,
                GVec3::Y,
                size / COAL_SIZE,
            ),
            coats: Coats::default(),
            room: self.index,
            cut_under: f32::NAN,
        });
    }

    fn sails(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        let (across, inward) = frame(&slot.side);
        let start = slot.side_start(slot.from + 0.1);
        let thick = 0.3f32;
        let scale = GVec3::new(
            SAIL_LONG / BUNDLE_SIZE.x,
            thick / BUNDLE_SIZE.y,
            thick / BUNDLE_SIZE.z,
        );
        let mut put = |off: f64, up: f64, shift: f64| {
            let at = point(
                &slot.side,
                start + shift * slot.side.sign(),
                off,
                up + thick as f64 * 0.5,
            );
            pieces.push(Piece {
                part: BUNDLE,
                place: stand_scaled(at, across, inward, GVec3::Y, scale),
                coats: Coats::default(),
                room: self.index,
                cut_under: f32::NAN,
            });
        };
        put(slot.off + 0.17, 0.0, 0.0);
        put(slot.off + 0.5, 0.0, 0.05);
        if !seed.is_multiple_of(3) {
            put(slot.off + 0.33, thick as f64 * 0.85, 0.03);
        }
    }

    fn cars(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        let (across, inward) = frame(&slot.side);
        for (count, off) in [0.08, 0.2].into_iter().enumerate() {
            let start = slot.side_start(slot.from + 0.1 + 0.15 * count as f64);
            let at = point(&slot.side, start, slot.off + off, 0.0);
            let turn = jitter(seed >> (3 * count), 0.06);
            let way = rotate(across, turn);
            pieces.push(Piece {
                part: CHAIN,
                place: stand_scaled(at, way, way.cross(GVec3::Y), GVec3::Y, GVec3::ONE),
                coats: Coats::default(),
                room: self.index,
                cut_under: f32::NAN,
            });
        }
        let middle = slot.to - 0.35;
        let levels = 1 + seed as usize % 3;
        for level in 0..levels {
            let at = point(
                &slot.side,
                middle,
                slot.off + CHOCK.y as f64 * 0.5 + 0.03,
                level as f64 * CHOCK.z as f64,
            );
            let way = rotate(across, jitter(seed >> (5 + level), 0.12));
            pieces.push(Piece {
                part: CRATE,
                place: stand_scaled(at, way, way.cross(GVec3::Y), GVec3::Y, CHOCK / CRATE_SIZE),
                coats: Coats::default(),
                room: self.index,
                cut_under: f32::NAN,
            });
        }
        let _ = inward;
    }

    fn chest(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        let (across, inward) = frame(&slot.side);
        let at = point(
            &slot.side,
            slot.middle(),
            slot.off + CHEST.y as f64 * 0.5,
            0.0,
        );
        let way = rotate(across, jitter(seed >> 2, 0.04));
        let finish = if seed.is_multiple_of(3) {
            Finish::Tread
        } else {
            Finish::Wood
        };
        pieces.push(Piece {
            part: CRATE,
            place: stand_scaled(at, way, way.cross(GVec3::Y), GVec3::Y, CHEST / CRATE_SIZE),
            coats: Coats::painted(finish),
            room: self.index,
            cut_under: f32::NAN,
        });
        let _ = inward;
    }
}

/// A side of beef hangs longer than a carcass of mutton, a ham or a bird shorter.
pub fn hung_scale(name: &str) -> f32 {
    let name = name.to_lowercase();
    if name.contains("beef") {
        1.25
    } else if name.contains("bacon") || name.contains("poultry") {
        0.7
    } else {
        1.0
    }
}

type Fill<'a> = fn(&Stow<'a>, &Slot, u32, &mut Vec<Piece>);

#[derive(Clone, Copy)]
struct Slots {
    long: f64,
    deep: f64,
    high: f64,
    gap: f64,
    /// Under a deckhead too low for `high`, stowed as high as this still: its fill keeps under.
    least: f64,
}

/// Its middle so far along the side, its back so far off it.
#[derive(Clone, Copy)]
struct Spot<'s> {
    side: &'s Side,
    room: usize,
    middle: f64,
    off: f64,
}

#[derive(Clone, Debug)]
struct Slot {
    side: Side,
    from: f64,
    to: f64,
    off: f64,
    deep: f64,
    headroom: f64,
}

impl Slot {
    fn middle(&self) -> f64 {
        (self.from + self.to) * 0.5
    }

    fn half(&self, first: bool) -> Slot {
        let middle = self.middle();
        let (from, to) = if first == (self.side.sign() > 0.0) {
            (self.from, middle)
        } else {
            (middle, self.to)
        };
        Slot {
            from,
            to,
            ..self.clone()
        }
    }

    /// Where a piece laid along the side from here starts, in the side's along.
    fn side_start(&self, at: f64) -> f64 {
        if self.side.sign() > 0.0 {
            at
        } else {
            self.from + self.to - at
        }
    }
}

trait SideWays {
    fn sign(&self) -> f64;
    fn plan_at(&self, along: f64, off: f64) -> Vec2;
}

impl SideWays for Side {
    /// 1 if the side's along runs up its axis, -1 down it.
    fn sign(&self) -> f64 {
        if self.along.x + self.along.y > 0.0 {
            1.0
        } else {
            -1.0
        }
    }

    fn plan_at(&self, along: f64, off: f64) -> Vec2 {
        let at = self.at(along, 0.0, off);
        Vec2::new(at.x, at.z)
    }
}

/// Along the side and into the room, in her ship space.
fn frame(side: &Side) -> (GVec3, GVec3) {
    let across = way(side.along);
    let inward = way(Vec2::new(-side.outward.x, -side.outward.y));
    (across, inward)
}

fn point(side: &Side, along: f64, off: f64, up: f64) -> GVec3 {
    axes::point(side.at(along, up, off))
}

fn plan(side: &Side, from: f64, to: f64, near: f64, far: f64) -> Rect2 {
    let a = side.plan_at(from, near);
    let b = side.plan_at(to, far);
    Rect2::from_xywh(
        a.x.min(b.x),
        a.y.min(b.y),
        (a.x - b.x).abs(),
        (a.y - b.y).abs(),
    )
}

fn board(
    side: &Side,
    room: usize,
    along: Range<f64>,
    off: f64,
    up: f64,
    high: f64,
    thick: f32,
) -> Piece {
    let (from, to) = (along.start, along.end);
    let (across, inward) = frame(side);
    let start = if side.sign() > 0.0 { from } else { to };
    Piece {
        part: BOARD,
        place: stand_scaled(
            point(side, start, off, up),
            across,
            inward,
            GVec3::Y,
            GVec3::new((to - from) as f32, thick / BOARD_THICK, high as f32),
        ),
        coats: Coats::default(),
        room,
        cut_under: f32::NAN,
    }
}

/// Cut at the floor, turned end for end by the seed.
fn heap(
    spot: Spot,
    long: f64,
    deep: f64,
    high: f64,
    floor: f64,
    seed: u32,
    finish: Finish,
) -> Piece {
    let Spot {
        side,
        room,
        middle,
        off,
    } = spot;
    let (across, inward) = frame(side);
    let at = point(side, middle, off + deep * 0.5, 0.0);
    let flip = if seed & 1 == 0 { 1.0 } else { -1.0 };
    let scale = GVec3::new(
        long as f32 / HEAP_SIZE.x,
        deep as f32 / HEAP_SIZE.y,
        high as f32 / HEAP_SIZE.z,
    );
    Piece {
        part: HEAP,
        place: stand_scaled(at, across * flip, inward * flip, GVec3::Y, scale),
        coats: Coats::recoated(&[(Finish::Ice, finish)]),
        room,
        cut_under: floor as f32 + 0.005,
    }
}

/// Under the deckhead and STACK_HIGHEST; each box a little turned and shifted by the seed.
fn boxes(spot: Spot, levels: usize, headroom: f64, seed: u32, pieces: &mut Vec<Piece>) {
    let Spot {
        side,
        room,
        middle,
        off,
    } = spot;
    let (across, _) = frame(side);
    let high = FISH_BOX.z as f64;
    let most = ((STACK_HIGHEST.min(headroom - UNDER_DECKHEAD)) / high)
        .floor()
        .max(0.0) as usize;
    for level in 0..levels.min(most) {
        let wobble = seed.rotate_left(3 * level as u32 + 2);
        let along = middle + jitter(wobble, 0.025) as f64;
        let at = point(
            side,
            along,
            off + FISH_BOX.y as f64 * 0.5 + jitter(wobble >> 7, 0.015) as f64,
            level as f64 * high,
        );
        let way = rotate(across, jitter(wobble >> 13, 0.05));
        pieces.push(Piece {
            part: CRATE,
            place: stand_scaled(
                at,
                way,
                way.cross(GVec3::Y),
                GVec3::Y,
                FISH_BOX / CRATE_SIZE,
            ),
            coats: Coats::default(),
            room,
            cut_under: f32::NAN,
        });
    }
}

fn coils(spot: Spot, count: usize, seed: u32, finish: Finish, pieces: &mut Vec<Piece>) {
    let Spot {
        side,
        room,
        middle,
        off,
    } = spot;
    let (across, _) = frame(side);
    for level in 0..count {
        let turn = ((seed.rotate_left(7 * level as u32) % 628) as f32) / 100.0;
        let way = rotate(across, turn);
        // The model's coil is off its middle by its tail: its middle over the spot.
        let at = point(side, middle, off, level as f64 * 0.085) - way * 0.11;
        pieces.push(Piece {
            part: COIL,
            place: stand_scaled(at, way, way.cross(GVec3::Y), GVec3::Y, GVec3::ONE),
            coats: Coats::recoated(&[(Finish::Canvas, finish)]),
            room,
            cut_under: f32::NAN,
        });
    }
}

fn crates(slot: &Slot, room: usize, seed: u32, painted: Option<Finish>, pieces: &mut Vec<Piece>) {
    let side = &slot.side;
    let (across, inward) = frame(side);
    let long = slot.to - slot.from;
    let columns = ((long / (CRATE_SIZE.x as f64 + 0.05)).floor() as usize).max(1);
    let dunnage = painted.is_none();
    let lift = if dunnage { 0.05 } else { 0.0 };
    if dunnage {
        for end in [0.2, long - 0.35] {
            let start = slot.side_start(slot.from + end);
            let at = point(side, start, slot.off, 0.0);
            pieces.push(Piece {
                part: BOARD,
                place: stand_scaled(
                    at,
                    across,
                    -GVec3::Y,
                    inward,
                    GVec3::new(0.15, 0.05 / BOARD_THICK, slot.deep as f32 - 0.05),
                ),
                coats: Coats::default(),
                room,
                cut_under: f32::NAN,
            });
        }
    }
    let most = (((slot.headroom - UNDER_DECKHEAD - lift).min(CARGO_HIGH)) / CRATE_SIZE.z as f64)
        .floor()
        .max(0.0) as usize;
    for column in 0..columns {
        let middle = slot.from + long * (column as f64 + 0.5) / columns as f64;
        let levels = (1 + (seed >> (2 * column + 3)) as usize % 3).min(most);
        for level in 0..levels {
            let wobble = seed.rotate_left(5 * (column * 3 + level) as u32 + 1);
            let turn = if level + 1 == levels {
                jitter(wobble, 0.12)
            } else {
                jitter(wobble, 0.03)
            };
            let way = rotate(across, turn);
            let at = point(
                side,
                middle,
                slot.off + CRATE_SIZE.y as f64 * 0.5 + 0.02,
                lift + level as f64 * CRATE_SIZE.z as f64,
            );
            pieces.push(Piece {
                part: CRATE,
                place: stand_scaled(at, way, way.cross(GVec3::Y), GVec3::Y, GVec3::ONE),
                coats: painted.map_or_else(Coats::default, Coats::painted),
                room,
                cut_under: f32::NAN,
            });
        }
    }
}

/// Sacks of flour or roots in stacks, each turned end for end on the one under it.
fn goods(slot: &Slot, room: usize, seed: u32, pieces: &mut Vec<Piece>) {
    let side = &slot.side;
    let (across, _) = frame(side);
    let long = slot.to - slot.from;
    let columns = ((long / f64::from(GOODS_SIZE.x + 0.02)).floor() as usize).max(1);
    let under = (slot.headroom - UNDER_DECKHEAD) as f32 - GOODS_SIZE.z;
    let most = ((under / GOODS_RISE).floor().max(0.0) as usize + 1).min(GOODS_LEVELS);
    let coats = if (seed >> 5).is_multiple_of(3) {
        Coats::recoated(&[(Finish::Canvas, Finish::Hemp)])
    } else {
        Coats::default()
    };
    for column in 0..columns {
        let middle = slot.from + long * (column as f64 + 0.5) / columns as f64;
        let levels = 2 + (seed >> (2 * column + 4)) as usize % (GOODS_LEVELS - 1);
        for level in 0..levels.min(most) {
            let wobble = seed.rotate_left((column * GOODS_LEVELS + level) as u32 * 5 + 3);
            let turned = if level % 2 == 0 { across } else { -across };
            let way = rotate(turned, jitter(wobble, 0.06));
            let at = point(
                side,
                middle + f64::from(jitter(wobble >> 7, 0.015)),
                slot.off + f64::from(GOODS_SIZE.y) * 0.5 + 0.01,
                f64::from(level as f32 * GOODS_RISE),
            );
            pieces.push(Piece {
                part: GOODS,
                place: stand_scaled(at, way, way.cross(GVec3::Y), GVec3::Y, GVec3::ONE),
                coats: coats.clone(),
                room,
                cut_under: f32::NAN,
            });
        }
    }
}

fn sacks(slot: &Slot, room: usize, seed: u32, pieces: &mut Vec<Piece>) {
    let side = &slot.side;
    let (across, inward) = frame(side);
    let scale = 1.4f32;
    let wide = SACK_SIZE.x * scale + 0.02;
    let count = (((slot.to - slot.from) as f32 / wide).floor() as usize).max(1);
    for row in 0..2usize {
        for index in 0..count {
            let wobble = seed.rotate_left((row * 7 + index) as u32 * 3 + 1);
            if row == 1 && wobble.is_multiple_of(4) {
                continue;
            }
            let along = slot.from + (index as f64 + 0.5) * (slot.to - slot.from) / count as f64;
            let off = slot.off + row as f64 * (SACK_SIZE.y * scale) as f64 + 0.01;
            let way = rotate(across, jitter(wobble, 0.15));
            let at = point(side, along, off, 0.0) + inward * jitter(wobble >> 9, 0.02);
            pieces.push(Piece {
                part: SACK,
                place: stand_scaled(at, way, way.cross(GVec3::Y), GVec3::Y, GVec3::ONE * scale),
                coats: Coats::default(),
                room,
                cut_under: f32::NAN,
            });
        }
    }
}

fn tarpaulin(slot: &Slot, room: usize, seed: u32, pieces: &mut Vec<Piece>) {
    let side = &slot.side;
    let (across, inward) = frame(side);
    let high = (0.9 + 0.3 * (seed % 3) as f64).min(slot.headroom - UNDER_DECKHEAD);
    let size = GVec3::new(
        (slot.to - slot.from) as f32 - 0.1,
        slot.deep as f32 - 0.05,
        high as f32,
    );
    let at = point(side, slot.middle(), slot.off + size.y as f64 * 0.5, 0.0);
    pieces.push(Piece {
        part: CRATE,
        place: stand_scaled(at, across, inward, GVec3::Y, size / CRATE_SIZE),
        coats: Coats::painted(Finish::Tarpaulin),
        room,
        cut_under: f32::NAN,
    });
}

/// `turn` in radians about the up.
fn rotate(way: GVec3, turn: f32) -> GVec3 {
    let (sin, cos) = turn.sin_cos();
    GVec3::new(way.x * cos - way.z * sin, way.y, way.x * sin + way.z * cos).normalize()
}

fn jitter(seed: u32, most: f32) -> f32 {
    ((seed % 2001) as f32 / 1000.0 - 1.0) * most
}

fn crosses(area: Rect2, a: Vec2, b: Vec2) -> bool {
    let steps = ((a.distance_to(b) / 0.1).ceil() as usize).max(1);
    (0..=steps).any(|step| area.has_point(a.lerp(b, step as f64 / steps as f64)))
}

fn off_line(a: Vec2, b: Vec2, at: Vec2) -> f64 {
    Geometry2D::get_closest_point_to_segment(at, a, b).distance_to(at)
}
