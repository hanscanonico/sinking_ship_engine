//! Her working spaces stowed (ADR 0046): what a hold, a store, a bunker, a sail locker, a car deck
//! or a crew's 'tween deck held on the night, set down along its walls from her data alone, so
//! the room reads as worked in and not as an empty box. HoldFittings (frames, stringers, racks
//! over a head's height) and VehicleFittings (lanes, lashing points) dress the same rooms' walls
//! and deck; this is their cargo.
//!
//! What a room holds (`Stowage`) is read off its kind and its name:
//!
//! - **A fish hold** (a hold named so: the trawler's): pounds along its sides — a steel
//!   stanchion every BAY, pound boards stacked POUND_HIGH between them POUND_DEEP off the side
//!   and a board across at each stanchion —, most of them filled with crushed ice to a height of
//!   their own, some stacked with fish boxes; at its ends stacks of wooden fish boxes, coiled
//!   warps and a heap of net.
//! - **A cargo hold or a store**: stows of crates on dunnage, canvas bales, rows of sacks, a
//!   stack under a tarred tarpaulin, coils of rope (a bosun's store more of them, a mail room or
//!   a baggage room sacks and trunks).
//! - **A coal bunker, a stokehold**: heaps of coal against its sides.
//! - **A sail locker**: sails furled in their bundles, two by two with one on top, and coils.
//! - **A car deck**: lashing chains and stacks of wheel chocks at the foot of its sides, inside
//!   the lashing points (VehicleFittings' LASHING_OFF): no car, none being in the kit.
//! - **A crew's or cadets' quarters or mess under her main deck** (not a liner's): sea chests
//!   along its walls, clear of its washstands and lockers (CabinFittings').
//!
//! Every stow stands against a side of the room, its back WALL_OFF (more off her shell, clear
//! of her frames) off the side's face, no deeper than its stowage allows, on her deck at the
//! room's floor all under it, inside her cells, under her deckhead: never in a doorway or
//! DOORWAY_CLEAR before one, never within STAIR_CLEAR of a stair or a hatch in the floor, never
//! across a rail, a ladder, a door's leaf or one of the match's props, nor where any box of hers
//! stands. The middle of every room is left as her data has it: the sim's bodies, which nothing
//! here holds off, walk it. Drawn only.
//!
//! The pieces are the kit's, mostly at their own size so the client draws each as an instance
//! of its piece's mesh: `stores_crate` (crates, bales in canvas, fish boxes, chests, chocks),
//! `mail_sack`, `rope_coil`, `chain_cable`, `furled_sail`, `hold_frame` (a pound's stanchion),
//! `stair_riser` (a board: dunnage, pound boards) and `growler_a` cut at the floor (a heap: ice,
//! coal, net). Which of a room's stows is which, how high and how turned is a hash of the room,
//! the side and the slot: the same every time, no wall clock.

use crate::axes;
use crate::fittings::{stand_scaled, way, Coats, Fittings, Kit};
use crate::machinery;
use crate::paint::Finish;
use crate::room_kind::RoomKind;
use crate::room_sides::{self, Side};
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;

pub const CRATE: &str = "stores_crate";
pub const SACK: &str = "mail_sack";
pub const COIL: &str = "rope_coil";
pub const CHAIN: &str = "chain_cable";
pub const BUNDLE: &str = "furled_sail";
pub const STANCHION: &str = "hold_frame";
pub const BOARD: &str = "stair_riser";
pub const HEAP: &str = "growler_a";
const PARTS: [&str; 8] = [CRATE, SACK, COIL, CHAIN, BUNDLE, STANCHION, BOARD, HEAP];

/// The models' sizes at their own scale (across, out of the wall, up), in metres.
pub const CRATE_SIZE: GVec3 = GVec3::new(0.7, 0.7, 0.6);
pub const SACK_SIZE: GVec3 = GVec3::new(0.26, 0.25, 0.46);
pub const BUNDLE_SIZE: GVec3 = GVec3::new(1.0, 0.34, 0.28);
/// A heap's model: across, out, and up over its foot (the growler's waterline).
pub const HEAP_SIZE: GVec3 = GVec3::new(2.4, 1.78, 0.6);
/// A board's thickness, the model's (its face 1 by 1).
pub const BOARD_THICK: f32 = 0.02;
pub const STANCHION_SIZE: GVec3 = GVec3::new(0.1, 0.06, 1.0);

/// How far off a side's face a stow's back stands, and off her shell (clear of her frames and
/// stringers, `hold_fittings`).
pub const WALL_OFF: f64 = 0.04;
pub const SHELL_OFF: f64 = 0.12;

/// How far from a side's ends a stow keeps; how far apart along a side a stow is looked for.
pub const SIDE_END: f64 = 0.05;
pub const STEP: f64 = 0.1;

/// How far before a doorway (or a side with no wall) nothing stands, and how far either side of
/// it along the side.
pub const DOORWAY_CLEAR: f64 = 1.3;
pub const DOORWAY_ASIDE: f64 = 0.4;

/// How far from a stair (in plan) and a hatch in the floor nothing stands; from a rail or a
/// ladder; from one of the match's props (past its radius).
pub const STAIR_CLEAR: f64 = 0.6;
/// A stair whose foot stands this far over a room's floor or more is over its deckhead.
pub const STAIR_OVER: f64 = 2.0;
pub const HOLE_CLEAR: f64 = 0.4;
pub const RAIL_CLEAR: f64 = 0.25;
pub const PROP_CLEAR: f64 = 0.4;

/// How far under her deckhead the top of a stow keeps at least.
pub const UNDER_DECKHEAD: f64 = 0.1;

/// A fish hold's pounds: a bay between two stanchions, its depth off the side, its boards' top
/// over the floor in POUND_BOARDS boards; the ice in it filled to between the least and the most
/// of its boards' height.
pub const BAY: f64 = 1.25;
pub const POUND_DEEP: f64 = 0.7;
pub const POUND_HIGH: f64 = 0.95;
pub const POUND_BOARDS: usize = 3;
pub const ICE_LEAST: f64 = 0.45;
pub const ICE_MOST: f64 = 0.82;

/// A fish box: along the side, out from it, high.
pub const FISH_BOX: GVec3 = GVec3::new(0.6, 0.4, 0.24);
/// The most boxes in a stack, and the highest a stack stands.
pub const BOXES_MOST: usize = 6;
pub const STACK_HIGHEST: f64 = 1.5;

/// A cargo stow's slot along a side, its depth, and the gap left between two.
pub const CARGO_SLOT: f64 = 1.5;
pub const CARGO_DEEP: f64 = 0.8;
pub const CARGO_GAP: f64 = 0.3;
/// The highest a cargo stow stands.
pub const CARGO_HIGH: f64 = 1.85;

/// A coal heap: its slot and depth, and its height at the least and the most.
pub const COAL_SLOT: f64 = 2.0;
pub const COAL_DEEP: f64 = 1.1;
pub const COAL_LEAST: f64 = 0.45;
pub const COAL_MOST: f64 = 0.9;

/// A sail locker's stow of bundles: its slot, depth, and how long a bundle.
pub const SAIL_SLOT: f64 = 2.6;
pub const SAIL_DEEP: f64 = 0.75;
pub const SAIL_LONG: f32 = 2.4;

/// A car deck's stow at the foot of a side: its slot, its depth (inside the lashing points), the
/// gap between two.
pub const CAR_SLOT: f64 = 2.4;
pub const CAR_DEEP: f64 = 0.3;
pub const CAR_GAP: f64 = 2.2;
/// A wheel chock: along, out, high.
pub const CHOCK: GVec3 = GVec3::new(0.32, 0.22, 0.14);

/// A sea chest: along, out, high; its slot and the gap between two.
pub const CHEST: GVec3 = GVec3::new(0.85, 0.45, 0.42);
pub const CHEST_SLOT: f64 = 0.95;
pub const CHEST_GAP: f64 = 0.35;

/// What a working space of hers holds.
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
}

/// What a room holds, by its kind and its name; None for a room left as it is.
pub fn stowage(layout: &ShipLayout, room: &ShipRoom, kind: RoomKind) -> Option<Stowage> {
    if room.crawl_space {
        return None;
    }
    let name = room.name.to_lowercase();
    let liner = layout.resource_name.contains("titanic");
    let below = room.floor_height < 0.0;
    match kind {
        RoomKind::Hold => Some(if name.contains("fish") {
            Stowage::Fish
        } else if name.contains("coal") || name.contains("bunker") {
            Stowage::Coal
        } else if name.contains("sail") {
            Stowage::Sails
        } else if name.contains("mail") || name.contains("baggage") {
            Stowage::Mail
        } else if name.contains("bosun") {
            Stowage::Bosun
        } else {
            Stowage::Cargo
        }),
        RoomKind::Vehicle => Some(Stowage::Cars),
        RoomKind::Engine if name.contains("stokehold") => Some(Stowage::Coal),
        RoomKind::Steerage if name.contains("sail") => Some(Stowage::Sails),
        RoomKind::Berths if below && !liner => Some(Stowage::Chests),
        RoomKind::Saloon | RoomKind::Steerage if below && !liner && name.contains("mess") => {
            Some(Stowage::Chests)
        }
        _ => None,
    }
}

/// A piece set down: its part, place and coats, the room it stows, and the height under which
/// it is cut (NaN for none: a heap is cut at the floor).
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

/// Every working space of hers stowed.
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
    for piece in pieces {
        if inside.0 != piece.room {
            let room = &layout.rooms[piece.room];
            let middle = room.area.get_center();
            inside = (
                piece.room,
                fittings.inside(axes::point_of(middle.x, room.floor_height + 1.0, middle.y)),
            );
        }
        fittings.cut_under = piece.cut_under;
        fittings.add_coated(piece.part, piece.place, inside.1, piece.coats);
    }
    fittings.cut_under = f32::NAN;
}

/// Every piece her working spaces are stowed with, room by room in her rooms' order; her doors'
/// leaves lie open over the rectangles given, at their sills.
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
    // What CabinFittings stands on the floors of the rooms chests go in (washstands, lockers),
    // kept clear of.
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
    for (index, stowage) in stowed {
        let room = &layout.rooms[index];
        let mut stow = Stow::of(layout, room, index, indoors, leaves);
        for &(_, at) in cabin.iter().filter(|(r, _)| *r == index) {
            stow.taken.push(Rect2::new(at, Vec2::ZERO).grow(0.6));
        }
        stow.stow(stowage, &mut pieces);
    }
    pieces
}

/// A room being stowed: what of hers stands in it, and what has been stowed so far.
struct Stow<'a> {
    layout: &'a ShipLayout,
    room: &'a ShipRoom,
    index: usize,
    floor: f64,
    sides: Vec<Side>,
    decks: Vec<Rect2>,
    solids: Vec<(Rect2, f64, f64)>,
    stairs: Vec<Rect2>,
    rails: Vec<(Vec2, Vec2)>,
    holes: Vec<Rect2>,
    gaps: Vec<Rect2>,
    leaves: Vec<Rect2>,
    props: Vec<(Vec2, f64)>,
    taken: Vec<Rect2>,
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
            .map(|b| (footprint(b), b.bottom, b.top))
            .filter(|(area, bottom, top)| {
                *top > floor + 0.02 && *bottom < floor + 3.0 && area.intersects(near, false)
            })
            .collect();
        let stairs = layout
            .ramps
            .iter()
            .filter(|r| {
                let low = r.start_height.min(r.end_height);
                let high = r.start_height.max(r.end_height);
                // A flight up from this floor or down through it, in the room (not one over
                // its deckhead, nor one behind its walls).
                low < floor + STAIR_OVER
                    && high > floor - 0.1
                    && r.area.intersects(room.area, false)
            })
            .map(|r| r.area.grow(STAIR_CLEAR))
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
        let mut stow = Stow {
            layout,
            room,
            index,
            floor,
            sides,
            decks,
            solids,
            stairs,
            rails,
            holes,
            gaps: Vec::new(),
            leaves,
            props,
            taken: Vec::new(),
            indoors,
        };
        stow.gaps = stow.doorways();
        stow
    }

    /// Before every stretch of a side no wall stands behind from the floor to a head's height (a
    /// doorway, or a side open to the next room), the plan nothing stands on.
    fn doorways(&self) -> Vec<Rect2> {
        let mut gaps = Vec::new();
        for side in &self.sides {
            if side.hull {
                continue;
            }
            let count = ((side.length() / STEP).ceil() as usize).max(1);
            let mut start = f64::NAN;
            for index in 0..=count {
                let along = side.from + side.length() * index as f64 / count as f64;
                let open = !side.backed(along - STEP * 0.5, along + STEP * 0.5, 0.1, 1.8);
                if open && start.is_nan() {
                    start = along;
                }
                if (!open || index == count) && !start.is_nan() {
                    gaps.push(plan(
                        side,
                        start - DOORWAY_ASIDE,
                        along + DOORWAY_ASIDE,
                        -0.2,
                        DOORWAY_CLEAR,
                    ));
                    start = f64::NAN;
                }
            }
        }
        gaps
    }

    /// Whether a stow may stand over a plan of hers up to a height over the floor.
    fn clear(&self, area: Rect2, high: f64) -> bool {
        self.why_not(area, high).is_none()
    }

    /// Why a stow may not stand over a plan of hers up to a height over the floor (what of hers
    /// is in its way), or None.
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
            .any(|&(at, radius)| distance(area, at) < radius + PROP_CLEAR)
        {
            return Some("prop");
        }
        // Under her deckhead all over it.
        for &p in &points[..5] {
            let deck = machinery::deckhead(self.layout, p, self.floor);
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

    /// How high her deckhead stands over the floor at a point of her plan (NaN under the sky).
    fn headroom(&self, at: Vec2) -> f64 {
        machinery::deckhead(self.layout, at, self.floor) - self.floor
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
                    0.7,
                    0.85,
                    STACK_HIGHEST,
                    0.1,
                    pieces,
                    Self::fish_end,
                ),
                Stowage::Cargo | Stowage::Bosun | Stowage::Mail => {
                    let fill: Fill<'a> = match stowage {
                        Stowage::Bosun => Self::bosun,
                        Stowage::Mail => Self::mail,
                        _ => Self::cargo,
                    };
                    self.row(
                        side, number, CARGO_SLOT, CARGO_DEEP, CARGO_HIGH, CARGO_GAP, pieces, fill,
                    )
                }
                Stowage::Coal => self.row(
                    side,
                    number,
                    COAL_SLOT,
                    COAL_DEEP,
                    COAL_MOST,
                    0.4,
                    pieces,
                    Self::coal,
                ),
                Stowage::Sails => self.row(
                    side,
                    number,
                    SAIL_SLOT,
                    SAIL_DEEP,
                    0.9,
                    0.3,
                    pieces,
                    Self::sails,
                ),
                Stowage::Cars if along_her => self.row(
                    side,
                    number,
                    CAR_SLOT,
                    CAR_DEEP,
                    0.35,
                    CAR_GAP,
                    pieces,
                    Self::cars,
                ),
                Stowage::Cars => {}
                Stowage::Chests => self.row(
                    side,
                    number,
                    CHEST_SLOT,
                    CHEST.y as f64 + 0.02,
                    0.5,
                    CHEST_GAP,
                    pieces,
                    Self::chest,
                ),
            }
        }
    }

    /// A side walked for slots so long and deep, each clear up to the height given a stow of
    /// `fill`'s, so far apart at least.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        side: &Side,
        number: usize,
        long: f64,
        deep: f64,
        high: f64,
        gap: f64,
        pieces: &mut Vec<Piece>,
        fill: Fill<'a>,
    ) {
        let off = if side.hull { SHELL_OFF } else { WALL_OFF };
        let mut from = side.from + SIDE_END;
        let mut count = 0u64;
        while from + long <= side.to - SIDE_END + 1e-9 {
            let area = plan(side, from, from + long, off, off + deep);
            if self.clear(area, high) {
                let slot = Slot {
                    side: side.clone(),
                    from,
                    to: from + long,
                    off,
                    deep,
                    headroom: self.headroom(area.get_center()),
                };
                let seed = hash(&[self.index as u64, number as u64, count]);
                fill(self, &slot, seed, pieces);
                self.taken.push(area.grow(gap * 0.5));
                count += 1;
                from += long + gap;
            } else {
                from += STEP;
            }
        }
    }

    /// A fish hold's side along her: pounds bay by bay, each run of them closed at its ends.
    fn pounds(&mut self, side: &Side, number: usize, pieces: &mut Vec<Piece>) {
        let off = if side.hull { SHELL_OFF } else { WALL_OFF };
        let mut from = side.from + SIDE_END;
        let mut bays: Vec<(f64, f64)> = Vec::new();
        while from + BAY <= side.to - SIDE_END + 1e-9 {
            let area = plan(side, from, from + BAY, off, off + POUND_DEEP);
            if self.clear(area, POUND_HIGH) {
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
            let seed = hash(&[room as u64, number as u64, count as u64, 7]);
            // Its boards stacked along its front, between the stanchions.
            let board_high = (POUND_HIGH - 0.02 * (POUND_BOARDS - 1) as f64) / POUND_BOARDS as f64;
            for level in 0..POUND_BOARDS {
                let up = level as f64 * (board_high + 0.02);
                pieces.push(board(
                    side,
                    room,
                    a + 0.05,
                    b - 0.05,
                    front,
                    up,
                    board_high,
                    0.04,
                ));
            }
            // What is in it.
            let inner_from = a + 0.06;
            let inner_to = b - 0.06;
            let headroom = self.headroom(side.plan_at((a + b) * 0.5, off + POUND_DEEP * 0.5));
            match seed % 10 {
                0 | 1 => {
                    // Fish boxes stacked in the pound.
                    let columns = 2;
                    let long = (inner_to - inner_from) / columns as f64;
                    for column in 0..columns {
                        let middle = inner_from + long * (column as f64 + 0.5);
                        let levels = 2 + (seed >> (4 + column)) as usize % 2;
                        boxes(
                            side,
                            room,
                            middle,
                            off + 0.04,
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
                        side,
                        room,
                        (inner_from + inner_to) * 0.5,
                        off + 0.02,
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
            // The stanchion, floor to deckhead, its face flush with the boards'.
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
            // A board across the pound at it, from the side to its front.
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

    /// A fish hold's end: stacks of fish boxes two deep, or coiled warps, or a heap of net.
    fn fish_end(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        let room = self.index;
        let middle = (slot.from + slot.to) * 0.5;
        match seed % 6 {
            0 => coils(
                &slot.side,
                room,
                middle,
                slot.off + 0.4,
                2 + (seed >> 4) as usize % 2,
                seed,
                Finish::Tarpaulin,
                pieces,
            ),
            1 => pieces.push(heap(
                &slot.side,
                room,
                middle,
                slot.off,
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
                        &slot.side,
                        room,
                        middle,
                        slot.off + row as f64 * (FISH_BOX.y as f64 + 0.03),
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
            4 => sacks(slot, self.index, seed, pieces),
            5 => tarpaulin(slot, self.index, seed, pieces),
            6 => {
                crates(&slot.half(true), self.index, seed, None, pieces);
                coils(
                    &slot.side,
                    self.index,
                    slot.middle() + 0.4,
                    slot.off + 0.35,
                    2,
                    seed,
                    Finish::Canvas,
                    pieces,
                );
            }
            _ => sacks(slot, self.index, seed, pieces),
        }
    }

    fn bosun(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        match seed % 4 {
            0 => crates(slot, self.index, seed, None, pieces),
            1 => tarpaulin(slot, self.index, seed, pieces),
            _ => {
                coils(
                    &slot.side,
                    self.index,
                    slot.middle() - 0.38,
                    slot.off + 0.35,
                    3,
                    seed,
                    Finish::Canvas,
                    pieces,
                );
                coils(
                    &slot.side,
                    self.index,
                    slot.middle() + 0.4,
                    slot.off + 0.35,
                    2,
                    seed >> 3,
                    Finish::Tarpaulin,
                    pieces,
                );
            }
        }
    }

    fn mail(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        match seed % 3 {
            0 => crates(slot, self.index, seed, Some(Finish::Leather), pieces),
            _ => sacks(slot, self.index, seed, pieces),
        }
    }

    fn coal(&self, slot: &Slot, seed: u32, pieces: &mut Vec<Piece>) {
        let share = ((seed >> 4) % 1000) as f64 / 1000.0;
        let high =
            (COAL_LEAST + (COAL_MOST - COAL_LEAST) * share).min(slot.headroom - UNDER_DECKHEAD);
        pieces.push(heap(
            &slot.side,
            self.index,
            slot.middle(),
            slot.off,
            slot.to - slot.from,
            slot.deep,
            high,
            self.floor,
            seed,
            Finish::Coal,
        ));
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
        // Two lashing chains laid along the foot of the side.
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
        // A stack of wheel chocks at its end.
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

/// What fills a slot: the room, the slot, its seed, the pieces it adds to.
type Fill<'a> = fn(&Stow<'a>, &Slot, u32, &mut Vec<Piece>);

/// A slot along a side a stow fills.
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

    /// Its first or last half along the side.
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

    /// Where along the side a piece laid along it from here starts, its along the side's.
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
    /// Whether the side's along runs up its axis (1) or down it (-1).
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

/// A side's way along it and its way into the room, in her ship space.
fn frame(side: &Side) -> (GVec3, GVec3) {
    let across = way(side.along);
    let inward = way(Vec2::new(-side.outward.x, -side.outward.y));
    (across, inward)
}

/// A point of her ship space by a side: so far along it, so far off its face, so high over the
/// floor.
fn point(side: &Side, along: f64, off: f64, up: f64) -> GVec3 {
    axes::point(side.at(along, up, off))
}

/// The plan of a stretch of a side, from one distance off its face to another.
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

/// A board standing on its edge along a side, from one distance along it to another, its face
/// so far off the side, its foot so high, so high and so thick.
#[allow(clippy::too_many_arguments)]
fn board(
    side: &Side,
    room: usize,
    from: f64,
    to: f64,
    off: f64,
    up: f64,
    high: f64,
    thick: f32,
) -> Piece {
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

/// A heap (ice, coal, net) over a stretch of a side so long and deep, its back so far off the
/// side, so high over the floor; cut at the floor, turned end for end by the seed.
#[allow(clippy::too_many_arguments)]
fn heap(
    side: &Side,
    room: usize,
    middle: f64,
    off: f64,
    long: f64,
    deep: f64,
    high: f64,
    floor: f64,
    seed: u32,
    finish: Finish,
) -> Piece {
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

/// A stack of fish boxes so many high (under the deckhead and STACK_HIGHEST), its back so far
/// off a side, its middle so far along it; each box a little turned and shifted by the seed.
#[allow(clippy::too_many_arguments)]
fn boxes(
    side: &Side,
    room: usize,
    middle: f64,
    off: f64,
    levels: usize,
    headroom: f64,
    seed: u32,
    pieces: &mut Vec<Piece>,
) {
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

/// Coils of rope laid one on another, so far along a side and off it.
#[allow(clippy::too_many_arguments)]
fn coils(
    side: &Side,
    room: usize,
    middle: f64,
    off: f64,
    count: usize,
    seed: u32,
    finish: Finish,
    pieces: &mut Vec<Piece>,
) {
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

/// Crates on dunnage two along, one to three high each (under the deckhead), in their own paint
/// or another's (a bale's canvas, a trunk's leather).
fn crates(slot: &Slot, room: usize, seed: u32, painted: Option<Finish>, pieces: &mut Vec<Piece>) {
    let side = &slot.side;
    let (across, inward) = frame(side);
    let long = slot.to - slot.from;
    let columns = ((long / (CRATE_SIZE.x as f64 + 0.05)).floor() as usize).max(1);
    let dunnage = painted.is_none();
    let lift = if dunnage { 0.05 } else { 0.0 };
    if dunnage {
        // Two boards across under the stow.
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

/// Rows of sacks along a side, two deep, a few lying on them.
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

/// A stow under a tarred tarpaulin.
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

/// A way turned about the up by so many radians.
fn rotate(way: GVec3, turn: f32) -> GVec3 {
    let (sin, cos) = turn.sin_cos();
    GVec3::new(way.x * cos - way.z * sin, way.y, way.x * sin + way.z * cos).normalize()
}

/// A number between -most and most from a seed's bits.
fn jitter(seed: u32, most: f32) -> f32 {
    ((seed % 2001) as f32 / 1000.0 - 1.0) * most
}

/// A box's or a cylinder's plan.
fn footprint(blocker: &sim::ship_blocker::ShipBlocker) -> Rect2 {
    if blocker.shape == sim::ship_blocker::BlockerShape::Cylinder {
        let r = blocker.radius;
        Rect2::from_xywh(blocker.centre.x - r, blocker.centre.y - r, 2.0 * r, 2.0 * r)
    } else {
        blocker.area
    }
}

/// Whether a line of her plan from a to b crosses a rectangle.
fn crosses(area: Rect2, a: Vec2, b: Vec2) -> bool {
    let steps = ((a.distance_to(b) / 0.1).ceil() as usize).max(1);
    (0..=steps).any(|step| area.has_point(a.lerp(b, step as f64 / steps as f64)))
}

/// How far a point lies from a rectangle (0 inside it).
fn distance(area: Rect2, at: Vec2) -> f64 {
    let dx = (area.position.x - at.x).max(at.x - area.end().x).max(0.0);
    let dy = (area.position.y - at.y).max(at.y - area.end().y).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

/// A 32-bit hash of a few numbers (FNV-1a over their bits).
fn hash(values: &[u64]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for value in values {
        for byte in value.to_le_bytes() {
            hash ^= byte as u32;
            hash = hash.wrapping_mul(0x0100_0193);
        }
    }
    hash
}
