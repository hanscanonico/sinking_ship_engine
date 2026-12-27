//! What each low box on her open decks is: a hatch over an opening or so named, else by shape.

use crate::axes;
use crate::her_walls::WALL_MAX;
use crate::on_top::{deck_on, over_a_hatch, SLIVER};
use glam::Vec3 as GVec3;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Hatch,
    Skylight,
    Locker,
    Bench,
    Post,
}

/// A hatch's coaming though no opening of her structure lies under it.
pub(crate) const HATCH_NAME: &str = "hatch";
pub const POST_SIDE: f64 = 0.7;
pub(crate) const LOCKER_TOP: f64 = 0.5;
pub(crate) const LOCKER_DEPTH: f64 = 0.7;
pub(crate) const BENCH_LONGEST: f64 = 2.0;

/// How far behind a bench's or a locker's long side a box has to stand to be its back.
pub(crate) const BACK_REACH: f64 = 0.05;

#[derive(Clone, Debug)]
pub struct Found<'a> {
    pub blocker: &'a ShipBlocker,
    pub index: usize,
    pub piece: Piece,
    /// A unit vector of her plan.
    pub facing: Vec2,
}

pub fn of<'a>(layout: &'a ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Found<'a>> {
    let mut found = Vec::new();
    let mut furnished: Option<Vec<bool>> = None;
    for (index, blocker) in layout.blockers.iter().enumerate() {
        if blocker.shape != BlockerShape::Box {
            continue;
        }
        if blocker.name == HATCH_NAME {
            found.push(Found {
                blocker,
                index,
                piece: Piece::Hatch,
                facing: Vec2::new(1.0, 0.0),
            });
            continue;
        }
        let area = blocker.area;
        let height = blocker.top - blocker.bottom;
        if !blocker.name.is_empty()
            || area.size.x.min(area.size.y) <= WALL_MAX
            || height > crate::her_measures::GEAR_HEIGHT as f64
            || height <= 0.0
        {
            continue;
        }
        let furnished =
            furnished.get_or_insert_with(|| crate::furniture_fittings::furnished(layout));
        let middle = area.get_center();
        if let Some(indoors) = indoors {
            if indoors(axes::point_of(
                middle.x,
                (blocker.bottom + blocker.top) * 0.5,
                middle.y,
            )) {
                continue;
            }
        }
        if furnished[index]
            || deck_on(layout, blocker)
            || crate::boat_boxes::is_boat(layout, blocker)
        {
            continue;
        }
        let piece = piece_of(layout, blocker);
        let facing = if piece == Piece::Bench || piece == Piece::Locker {
            -back_of(layout, blocker)
        } else {
            Vec2::new(1.0, 0.0)
        };
        found.push(Found {
            blocker,
            index,
            piece,
            facing,
        });
    }
    found
}

pub fn piece_of(layout: &ShipLayout, blocker: &ShipBlocker) -> Piece {
    match &layout.structure {
        Some(structure) if blocker.name != HATCH_NAME && !over_a_hatch(structure, blocker) => {}
        _ => return Piece::Hatch,
    }
    let size = blocker.area.size;
    if size.x.max(size.y) <= POST_SIDE {
        return Piece::Post;
    }
    if blocker.top - blocker.bottom <= LOCKER_TOP + SLIVER && size.x.min(size.y) <= LOCKER_DEPTH {
        return if size.x.max(size.y) <= BENCH_LONGEST {
            Piece::Bench
        } else {
            Piece::Locker
        };
    }
    Piece::Skylight
}

/// Toward a box as tall just behind it; else her centre line if along her, aft if across.
pub(crate) fn back_of(layout: &ShipLayout, blocker: &ShipBlocker) -> Vec2 {
    let area = blocker.area;
    let along_x = area.size.x >= area.size.y;
    let across = Vec2::axis(!along_x);
    let middle = area.get_center();
    let depth = if along_x { area.size.y } else { area.size.x };
    for side in [-1.0, 1.0] {
        let behind = middle + across * (side * (depth * 0.5 + BACK_REACH));
        for other in &layout.blockers {
            if std::ptr::eq(other, blocker) || other.shape != BlockerShape::Box {
                continue;
            }
            if other.bottom <= blocker.bottom + SLIVER
                && other.top >= blocker.top
                && other.area.has_point(behind)
            {
                return across * side;
            }
        }
    }
    if !along_x {
        return Vec2::new(-1.0, 0.0);
    }
    Vec2::new(0.0, if middle.y > 0.0 { -1.0 } else { 1.0 })
}
