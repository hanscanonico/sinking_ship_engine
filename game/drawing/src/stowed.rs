//! What stands of her stowed goods as solids, stack by stack, for her data (ADR 0486).

use crate::fittings::{EveryPart, Fittings};
use crate::hold_dressing::{self, Piece};
use crate::hold_fittings;
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use std::sync::Arc;

/// Metres: what stands lower is stepped over.
pub const LEAST: f64 = 0.25;
/// Two pieces share a stack from this much of an overlap, each way.
const SHARED: f64 = 0.03;
/// Stacks side by side are one solid across a slit this wide, their tops this near.
const SLIT: f64 = 0.12;
const LEVEL: f64 = 0.15;
const IN_LINE: f64 = 0.1;
/// A netted shelf as modelled: out from the side, its board's thickness, its goods over it.
const RACK_DEEP: f32 = 0.55;
const RACK_BOARD: f64 = 0.03;
const RACK_HIGH: f64 = 0.41;

/// A part's middle over its foot and its size, across, up and outward, as modelled.
fn modelled(part: &str) -> Option<(GVec3, GVec3)> {
    let (low, high) = match part {
        hold_dressing::CRATE => ([-0.35, 0.0, -0.35], [0.35, 0.6, 0.35]),
        hold_dressing::SACK => ([-0.13, 0.0, 0.0], [0.13, 0.46, 0.236]),
        hold_dressing::GOODS => ([-0.22, 0.0, -0.37], [0.22, 0.22, 0.37]),
        hold_dressing::BUNDLE => ([0.0, -0.13, -0.17], [1.0, 0.13, 0.17]),
        hold_dressing::BAGGAGE => ([-0.51, 0.0, 0.014], [0.51, 0.7, 0.513]),
        hold_dressing::CHAIRS => ([-0.32, 0.0, 0.0], [0.32, 1.11, 0.342]),
        hold_dressing::CARCASS => ([-0.177, -1.26, -0.112], [0.177, 0.0, 0.112]),
        // Coal and heaps slope: solid where they stand a foot deep, not at their toe.
        hold_dressing::COAL => ([-0.95, 0.0, 0.0], [0.95, 1.0, 0.75]),
        hold_dressing::HEAP => ([-1.0, 0.0, -0.7], [1.0, 0.55, 0.7]),
        hold_dressing::BOARD => ([0.0, 0.0, -0.018], [1.0, 1.0, 0.0]),
        _ => return None,
    };
    Some((GVec3::from(low), GVec3::from(high)))
}

#[derive(Clone, Copy, Debug)]
struct Stack {
    room: usize,
    low: Vec2,
    high: Vec2,
    bottom: f64,
    top: f64,
}

impl Stack {
    /// Square to her: a piece laid a little askew is as wide as it is straight.
    fn of(piece: &Piece, floor: f64) -> Option<Stack> {
        let (low, high) = modelled(piece.part)?;
        let place = piece.place;
        let up = f64::from(place.y_axis.y);
        let laid_flat = up.abs() < 0.01;
        if laid_flat {
            return None;
        }
        let middle = place.transform_point3((low + high) * 0.5);
        let across = place.x_axis.truncate();
        let outward = place.z_axis.truncate();
        let long = f64::from((high.x - low.x) * across.length()) * 0.5;
        let deep = f64::from((high.z - low.z) * outward.length()) * 0.5;
        let half = if across.x.abs() > across.z.abs() {
            Vec2::new(long, deep)
        } else {
            Vec2::new(deep, long)
        };
        let at = Vec2::new(f64::from(middle.x), f64::from(middle.z));
        // Down to the floor, hung meat too: nobody crawls under it.
        Some(Stack {
            room: piece.room,
            low: at - half,
            high: at + half,
            bottom: floor,
            top: f64::from(middle.y) + f64::from(high.y - low.y) * up * 0.5,
        })
    }

    fn joins(&self, other: &Stack) -> bool {
        if self.room != other.room {
            return false;
        }
        let shared = |a: &Stack, b: &Stack| {
            Vec2::new(
                a.high.x.min(b.high.x) - a.low.x.max(b.low.x),
                a.high.y.min(b.high.y) - a.low.y.max(b.low.y),
            )
        };
        let over = shared(self, other);
        if over.x > SHARED && over.y > SHARED {
            return true;
        }
        let level = (self.top - other.top).abs() < LEVEL;
        let line = |low: f64, high: f64| low.abs() < IN_LINE && high.abs() < IN_LINE;
        let (low, high) = (self.low - other.low, self.high - other.high);
        level
            && ((over.x > -SLIT && line(low.y, high.y)) || (over.y > -SLIT && line(low.x, high.x)))
    }

    fn with(self, other: Stack) -> Stack {
        Stack {
            room: self.room,
            low: Vec2::new(self.low.x.min(other.low.x), self.low.y.min(other.low.y)),
            high: Vec2::new(self.high.x.max(other.high.x), self.high.y.max(other.high.y)),
            bottom: self.bottom.min(other.bottom),
            top: self.top.max(other.top),
        }
    }
}

fn stacked(mut stacks: Vec<Stack>) -> Vec<Stack> {
    let mut at = 0;
    while at < stacks.len() {
        let joined = (at + 1..stacks.len()).find(|&other| stacks[at].joins(&stacks[other]));
        match joined {
            Some(other) => {
                let taken = stacks.remove(other);
                stacks[at] = stacks[at].with(taken);
                // What it now reaches may lie before it.
                at = 0;
            }
            None => at += 1,
        }
    }
    stacks
}

fn centimetres(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Room by room as `hold_dressing` lays them; none stands in her drawing's own plan.
pub fn solids(layout: &ShipLayout, pieces: &[Piece]) -> Vec<ShipBlocker> {
    let mut made = Vec::new();
    for pieces in pieces.chunk_by(|a, b| a.room == b.room) {
        let floor = layout.rooms[pieces[0].room].floor_height;
        let stacks = pieces.iter().filter_map(|piece| Stack::of(piece, floor));
        for stack in stacked(stacks.collect()) {
            if stack.top - floor < LEAST {
                continue;
            }
            let low = Vec2::new(centimetres(stack.low.x), centimetres(stack.low.y));
            let high = Vec2::new(centimetres(stack.high.x), centimetres(stack.high.y));
            made.push(ShipBlocker {
                area: Rect2::new(low, high - low),
                bottom: centimetres(stack.bottom),
                top: centimetres(stack.top),
                fitted: true,
                ..ShipBlocker::default()
            });
        }
    }
    made
}

/// Her data's text with these for her stows, a line each before her props.
pub fn stowed_text(text: &str, stows: &[ShipBlocker]) -> String {
    const OPEN: &str = "  \"stows\": [\n";
    const CLOSE: &str = "\n  ],\n";
    const PROPS: &str = "  \"props\": [";
    let number = crate::furnishing::number;
    let bare = match text.find(OPEN) {
        Some(at) => {
            let end = at + text[at..].find(CLOSE).expect("her stows' end") + CLOSE.len();
            format!("{}{}", &text[..at], &text[end..])
        }
        None => text.to_owned(),
    };
    if stows.is_empty() {
        return bare;
    }
    let line = |stow: &ShipBlocker| {
        let (at, size) = (stow.area.position, stow.area.size);
        format!(
            "    {{ \"class\": \"ShipStow\", \"area\": [{}, {}, {}, {}], \"bottom\": {}, \"top\": {} }}",
            number(at.x),
            number(at.y),
            number(size.x),
            number(size.y),
            number(stow.bottom),
            number(stow.top)
        )
    };
    let lines: Vec<String> = stows.iter().map(line).collect();
    let at = bare.find(PROPS).expect("her props");
    format!(
        "{}{OPEN}{}{CLOSE}{}",
        &bare[..at],
        lines.join(",\n"),
        &bare[at..]
    )
}

/// Her goods laid afresh, as her data is to hold them.
pub fn laid(layout: &Arc<ShipLayout>) -> Vec<ShipBlocker> {
    let mut made = solids(layout, &drawn(layout));
    made.extend(racks(layout));
    made
}

/// The netted shelves over her holds' goods, each with what it holds (ADR 0493).
fn racks(layout: &Arc<ShipLayout>) -> Vec<ShipBlocker> {
    let indoors = crate::ship_drawing::indoors(layout);
    let survey = crate::survey::Survey::new(layout);
    let indoors = indoors.as_ref().map(|i| &**i as &dyn Fn(GVec3) -> bool);
    let placed = hold_fittings::placements(layout, survey.kinds(), indoors);
    let racks = placed.iter().filter(|p| p.part == hold_fittings::RACK);
    let solid = racks.map(|rack| {
        let half = hold_fittings::RACK_LENGTH as f32 * 0.5;
        let ends = [
            GVec3::new(-half, 0.0, 0.0),
            GVec3::new(half, 0.0, RACK_DEEP),
        ];
        let [a, b] = ends.map(|end| rack.place.transform_point3(end));
        let low = Vec2::new(
            centimetres(f64::from(a.x.min(b.x))),
            centimetres(f64::from(a.z.min(b.z))),
        );
        let high = Vec2::new(
            centimetres(f64::from(a.x.max(b.x))),
            centimetres(f64::from(a.z.max(b.z))),
        );
        let shelf = f64::from(rack.place.w_axis.y);
        ShipBlocker {
            area: Rect2::new(low, high - low),
            bottom: centimetres(shelf - RACK_BOARD),
            top: centimetres(shelf + RACK_HIGH),
            fitted: true,
            ..ShipBlocker::default()
        }
    });
    solid.collect()
}

/// Her goods, piece by piece, as they are drawn.
pub fn drawn(layout: &Arc<ShipLayout>) -> Vec<Piece> {
    let Some(indoors) = crate::ship_drawing::indoors(layout) else {
        return Vec::new();
    };
    // Her doors as they are drawn, leaves leant: goods keep clear of them.
    let fittings = Fittings::new(&EveryPart, layout, crate::ship_drawing::indoors(layout));
    let leaves: Vec<(Rect2, f64)> = crate::door_fittings::lay(&fittings)
        .map_or_else(Vec::new, |laid| {
            laid.leaves.into_iter().zip(laid.leaves_at).collect()
        });
    let survey = crate::survey::Survey::new(layout);
    hold_dressing::placements(&survey, &*indoors, &leaves)
}
