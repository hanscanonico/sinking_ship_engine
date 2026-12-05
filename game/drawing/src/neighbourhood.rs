//! Her layout sorted along her into slices (Unity's `Neighbourhood`).

use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use std::sync::Arc;

/// How long a slice of her is, along her.
pub const SLICE: f64 = 2.0;

/// Her layout sorted along her into slices Slice long, so what stands within a reach of a
/// room — its decks, stairs, boxes and rooms — is found among the few in its slices and
/// not the thousands of a liner (DeckheadBeams, Cornices): a layout of those alone answers
/// a question asked of one room as hers does. One thread's: the layout it answers with is
/// its own, filled afresh at every question (Near), so a worker drawing her body asks one
/// of its own room after room, where a layout and its lists made for every room, and the
/// slices copied, were most of what her beams made (#312).
pub struct Neighbourhood {
    layout: Arc<ShipLayout>,
    aft: f64,
    platforms: Vec<Vec<usize>>,
    ramps: Vec<Vec<usize>>,
    blockers: Vec<Vec<usize>>,
    rooms: Vec<Vec<usize>>,
    /// The layout Near answers with: its own, kept from one question to the next.
    near: ShipLayout,
    /// What of hers each of its platforms, ramps, blockers and rooms is, by index in her
    /// layout: Unity's answer held her own objects, compared by reference.
    near_indices: NearIndices,
}

/// The indices in her layout of what the last Near found, in its order.
#[derive(Clone, Debug, Default)]
pub struct NearIndices {
    pub platforms: Vec<usize>,
    pub ramps: Vec<usize>,
    pub blockers: Vec<usize>,
    pub rooms: Vec<usize>,
}

impl Neighbourhood {
    pub fn new(layout: Arc<ShipLayout>) -> Neighbourhood {
        let mut aft = f64::INFINITY;
        let mut fore = f64::NEG_INFINITY;
        for platform in &layout.platforms {
            aft = aft.min(platform.area.position.x);
            fore = fore.max(platform.area.position.x + platform.area.size.x);
        }
        for room in &layout.rooms {
            aft = aft.min(room.area.position.x);
            fore = fore.max(room.area.position.x + room.area.size.x);
        }
        if aft.is_infinite() {
            aft = 0.0;
            fore = 0.0;
        }

        let aft = aft - SLICE;
        let slices = ((fore - aft) / SLICE).ceil() as usize + 2;
        let near = ShipLayout {
            structure: layout.structure.clone(),
            ..ShipLayout::default()
        };
        let mut made = Neighbourhood {
            aft,
            platforms: vec![Vec::new(); slices],
            ramps: vec![Vec::new(); slices],
            blockers: vec![Vec::new(); slices],
            rooms: vec![Vec::new(); slices],
            near,
            near_indices: NearIndices::default(),
            layout: Arc::clone(&layout),
        };
        for (index, platform) in layout.platforms.iter().enumerate() {
            let span = made.span(platform.area);
            sort(&mut made.platforms, index, span);
        }
        for (index, ramp) in layout.ramps.iter().enumerate() {
            let span = made.span(ramp.area);
            sort(&mut made.ramps, index, span);
        }
        for (index, blocker) in layout.blockers.iter().enumerate() {
            let span = made.span(box_of(blocker));
            sort(&mut made.blockers, index, span);
        }
        for (index, room) in layout.rooms.iter().enumerate() {
            let span = made.span(room.area);
            sort(&mut made.rooms, index, span);
        }
        made
    }

    /// A layout of what of hers stands within a reach of an area of her plan, in her own
    /// order, her structure hers: the neighbourhood's own, emptied and filled afresh at the
    /// next question, so read before the next is asked.
    pub fn near(&mut self, area: Rect2, reach: f64) -> &ShipLayout {
        self.near_with_indices(area, reach).0
    }

    /// Near's layout, and the index in her layout of each thing it holds.
    pub fn near_with_indices(&mut self, area: Rect2, reach: f64) -> (&ShipLayout, &NearIndices) {
        let x0 = area.position.x - reach;
        let z0 = area.position.y - reach;
        let x1 = area.position.x + area.size.x + reach;
        let z1 = area.position.y + area.size.y + reach;
        let (first, last) = self.span_of(x0, x1);
        let layout = &self.layout;
        let near = &mut self.near;
        let indices = &mut self.near_indices;
        near.platforms.clear();
        near.ramps.clear();
        near.blockers.clear();
        near.rooms.clear();
        indices.platforms.clear();
        indices.ramps.clear();
        indices.blockers.clear();
        indices.rooms.clear();
        for index in found(&self.platforms, first, last) {
            if meets(layout.platforms[index].area, x0, z0, x1, z1) {
                near.platforms.push(layout.platforms[index].clone());
                indices.platforms.push(index);
            }
        }
        for index in found(&self.ramps, first, last) {
            if meets(layout.ramps[index].area, x0, z0, x1, z1) {
                near.ramps.push(layout.ramps[index].clone());
                indices.ramps.push(index);
            }
        }
        for index in found(&self.blockers, first, last) {
            if meets(box_of(&layout.blockers[index]), x0, z0, x1, z1) {
                near.blockers.push(layout.blockers[index].clone());
                indices.blockers.push(index);
            }
        }
        for index in found(&self.rooms, first, last) {
            if meets(layout.rooms[index].area, x0, z0, x1, z1) {
                near.rooms.push(layout.rooms[index].clone());
                indices.rooms.push(index);
            }
        }
        (&self.near, &self.near_indices)
    }

    fn span(&self, area: Rect2) -> (usize, usize) {
        self.span_of(area.position.x, area.position.x + area.size.x)
    }

    fn span_of(&self, from: f64, to: f64) -> (usize, usize) {
        let last = self.platforms.len() as i64 - 1;
        let first = (((from - self.aft) / SLICE).floor() as i64).clamp(0, last.max(0));
        let end = (((to - self.aft) / SLICE).floor() as i64)
            .min(last)
            .max(first);
        (first as usize, end as usize)
    }
}

/// A blocker's footprint: its box, or the square about its circle.
fn box_of(blocker: &ShipBlocker) -> Rect2 {
    if blocker.shape == BlockerShape::Box {
        blocker.area
    } else {
        Rect2::from_xywh(
            blocker.centre.x - blocker.radius,
            blocker.centre.y - blocker.radius,
            blocker.radius * 2.0,
            blocker.radius * 2.0,
        )
    }
}

fn meets(area: Rect2, x0: f64, z0: f64, x1: f64, z1: f64) -> bool {
    area.position.x <= x1
        && area.position.x + area.size.x >= x0
        && area.position.y <= z1
        && area.position.y + area.size.y >= z0
}

fn sort(slices: &mut [Vec<usize>], index: usize, span: (usize, usize)) {
    for slice in &mut slices[span.0..=span.1] {
        slice.push(index);
    }
}

/// Each index in the slices from one to another once, in order.
fn found(slices: &[Vec<usize>], first: usize, last: usize) -> Vec<usize> {
    if last <= first {
        return slices[first].clone();
    }
    let mut found: Vec<usize> = slices[first..=last].concat();
    found.sort_unstable();
    found.dedup();
    found
}
