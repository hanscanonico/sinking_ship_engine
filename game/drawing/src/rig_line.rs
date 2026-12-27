//! A line of her rigging: how it hangs, what it is drawn as, and what it must clear.

use crate::fittings::{Coats, Fittings, MadeFast};
use crate::spars::Stack;
use crate::stair_fittings;
use crate::stands::cross;
use glam::{Mat4, Vec3 as GVec3};
use sim::brawl_rules::BrawlRules;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::RampAxis;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

pub const ROPE: &str = "rig_rope";
pub const WIRE: &str = "rig_wire";
pub const BOOM: &str = "derrick_boom";
pub const BAND: &str = "gooseneck_band";
pub(crate) const SPREADER: &str = "aerial_spreader";
pub(crate) const WIRES: &[&str] = &[ROPE, WIRE];

/// The thickness each part is made at (rigging.py); a band's is its mast's.
pub const LINE_MADE: f64 = 0.025;
pub const BOOM_MADE: f64 = 0.14;
pub(crate) const BAND_MADE: f64 = 0.2;
pub const SPREADER_MADE: f64 = 0.08;

/// Sag at the middle as a share of the ends' distance across her plan.
pub const TAUT: f64 = 0.005;

/// Metres a straight piece may stand off a hanging line's curve.
pub const SAG_KEPT: f64 = 0.02;
pub const MOST_PIECES: usize = 12;

/// Times a line in a body's way is tried hanging half as low before it is drawn straight.
pub(crate) const EASED: usize = 3;

/// How near the face of a spar it is fixed to a line may come.
pub const TOLERANCE: f64 = 0.12;
pub const STEP: f64 = 0.1;

/// How long a slice of a stair's run is taken as one top, as high as its upper end.
pub(crate) const RAMP_SLICE: f64 = 0.25;

/// Where on her plan no body stands for a line to keep clear of: outboard of her rail.
pub type Outside<'a> = Arc<dyn Fn(Vec2) -> bool + Send + Sync + 'a>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// Hung by whoever strings it: a davit's span or fall.
    Unnamed,
    Halyard,
    Stay,
    Backstay,
    Bobstay,
    FunnelStay,
    Shroud,
    TopmastShroud,
    Futtock,
    Ratline,
    Deadeyes,
    Chain,
    Screw,
    Lift,
    Boom,
    Gooseneck,
    Runner,
    Hook,
    Aerial,
    Bridle,
    Spreader,
    Lead,
    Yard,
    Furled,
    SpankerBoom,
    Gaff,
    Bowsprit,
    JibBoom,
    Knighthead,
    Bunting,
    Washing,
}

#[derive(Clone)]
pub struct Line<'a> {
    pub from: Vec3,
    pub to: Vec3,
    pub thickness: f64,
    pub part: &'static str,
    pub kind: LineKind,
    pub spars: Vec<&'a ShipBlocker>,
    pub outside: Option<Outside<'a>>,
    /// Metres under the straight run at its middle.
    pub sag: f64,
    /// Both ends of the whole it is a piece of (an aerial, a derrick); None for a line by itself.
    pub whole: Option<[Vec3; 2]>,
}

impl<'a> Line<'a> {
    pub fn new(from: Vec3, to: Vec3, thickness: f64, part: &'static str) -> Line<'a> {
        Line {
            from,
            to,
            thickness,
            part,
            kind: LineKind::Unnamed,
            spars: Vec::new(),
            outside: None,
            sag: 0.0,
            whole: None,
        }
    }

    /// None for a spar standing by itself.
    pub fn made_fast(&self, stacks: &[Stack]) -> Option<MadeFast> {
        if self.whole.is_none() && !WIRES.contains(&self.part) {
            return None;
        }
        let ends = self.whole.unwrap_or([self.from, self.to]);
        let holds = |stack: &Stack| ends.iter().any(|&end| stack.holds(crate::axes::point(end)));
        Some(MadeFast {
            ends: ends.map(|end| end.x as f32),
            funnel: stacks.iter().position(holds).map(|at| at as u8),
        })
    }

    /// As it hangs: a parabola, `sag` under the straight run at its middle.
    pub fn at(&self, share: f64) -> Vec3 {
        let straight = self.from + ((self.to - self.from) * share);
        straight - Vec3::new(0.0, 4.0 * self.sag * share * (1.0 - share), 0.0)
    }
}

/// A line straight up and down hangs straight.
pub fn hang(from: Vec3, to: Vec3, slack: f64) -> f64 {
    let (x, z) = (to.x - from.x, to.z - from.z);
    slack * ((x * x) + (z * z)).sqrt()
}

impl std::fmt::Debug for Line<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Line")
            .field("from", &self.from)
            .field("to", &self.to)
            .field("thickness", &self.thickness)
            .field("part", &self.part)
            .field("kind", &self.kind)
            .field("spars", &self.spars.len())
            .field("outside", &self.outside.is_some())
            .field("sag", &self.sag)
            .finish()
    }
}

pub(crate) fn set_down(fittings: &mut Fittings, line: &Line, stacks: &[Stack]) {
    let fast = line.made_fast(stacks);
    for at in places(line) {
        match fast {
            Some(to) => fittings.add_made_fast(line.part, at, to, Coats::default()),
            None => fittings.add(line.part, at, false),
        }
    }
}

/// A parabola's chord in n pieces stands its sag over n² off it; a spar is never bent.
pub fn pieces(line: &Line) -> usize {
    if line.sag <= SAG_KEPT || (line.part != ROPE && line.part != WIRE) {
        return 1;
    }
    ((line.sag / SAG_KEPT).sqrt().ceil() as usize).clamp(1, MOST_PIECES)
}

pub fn places(line: &Line) -> Vec<Mat4> {
    let count = pieces(line);
    if count == 1 {
        return vec![place(line)];
    }

    (0..count)
        .map(|index| {
            let piece = Line::new(
                line.at(index as f64 / count as f64),
                line.at((index + 1) as f64 / count as f64),
                line.thickness,
                line.part,
            );
            place(&piece)
        })
        .collect()
}

/// Its first end at the pivot, its +X drawn out to the other, across to its thickness.
pub fn place(line: &Line) -> Mat4 {
    let from = crate::axes::point(line.from);
    let to = crate::axes::point(line.to);
    let along = to - from;
    let length = along.length();
    let mut way = if length > 1e-6 {
        along / length
    } else {
        GVec3::Y
    };
    // Unity's Vector3.right is her starboard.
    let mut side = cross(
        way,
        if way.y.abs() > 0.9 {
            GVec3::Z
        } else {
            GVec3::Y
        },
    )
    .normalize();
    let mut other = cross(way, side);
    let thick: f32;
    let mut drawn = length;
    match line.part {
        BOOM => thick = (line.thickness / BOOM_MADE) as f32,
        BAND => {
            thick = (line.thickness / BAND_MADE) as f32;
            drawn = 1.0;
        }
        SPREADER => {
            thick = (line.thickness / SPREADER_MADE) as f32;
            side = GVec3::Y;
            other = cross(way, side);
        }
        YARD | FURL => {
            thick = (line.thickness
                / if line.part == YARD {
                    YARD_MADE
                } else {
                    FURL_MADE
                }) as f32;
            upright(way, &mut side, &mut other);
        }
        DEADEYES => {
            // Made at its length, along the shroud up from its channel.
            thick = 1.0;
            drawn = 1.0;
            upright(way, &mut side, &mut other);
        }
        HOOK => {
            // Its pivot at the top, its hook down -X: drawn from its foot up, unscaled.
            thick = 1.0;
            drawn = 1.0;
            way = GVec3::Y;
            side = GVec3::Z;
            other = GVec3::X;
        }
        _ => thick = (line.thickness / LINE_MADE) as f32,
    }

    // The model's third axis is Unity's mirrored (stands::stand): its other way negated.
    Mat4::from_cols(
        (way * drawn).extend(0.0),
        (side * thick).extend(0.0),
        (-other * thick).extend(0.0),
        from.extend(1.0),
    )
}

/// A part's up (+Z in Blender) kept as near her up as its line lets it.
pub(crate) fn upright(way: GVec3, side: &mut GVec3, other: &mut GVec3) {
    let up = GVec3::Y - (way * GVec3::Y.dot(way));
    if up.length_squared() < 1e-6 {
        return;
    }

    *side = up.normalize();
    *other = cross(way, *side);
}

pub(crate) fn same(a: &ShipBlocker, b: &ShipBlocker) -> bool {
    std::ptr::eq(a, b)
}

pub(crate) fn index_of(spars: &[&ShipBlocker], spar: &ShipBlocker) -> Option<usize> {
    spars.iter().position(|each| same(each, spar))
}

/// Each point near a spar it is fixed to, outside, or a body's height and jump over every top.
pub fn clears(layout: &ShipLayout, rules: &BrawlRules, line: &Line) -> bool {
    let tops = tops_under(layout, rules, line.from, line.to, true, &line.spars);
    clears_tops(rules, &tops, line)
}

/// The tops are found once: a line never hangs out past its ends' plan.
pub fn settled<'a>(layout: &ShipLayout, rules: &BrawlRules, line: Line<'a>) -> Option<Line<'a>> {
    let tops = tops_under(layout, rules, line.from, line.to, true, &line.spars);
    let mut line = line;
    for _ in 0..EASED {
        if clears_tops(rules, &tops, &line) {
            return Some(line);
        }
        if line.sag == 0.0 {
            return None;
        }
        line.sag *= 0.5;
    }

    line.sag = 0.0;
    clears_tops(rules, &tops, &line).then_some(line)
}

fn clears_tops(rules: &BrawlRules, tops: &[(Rect2, f64)], line: &Line) -> bool {
    let half = line.thickness * 0.5;
    let headroom = rules.body_height + rules.jump_height;
    let length = (line.to - line.from).length();
    let steps = 1.max((length / STEP).ceil() as i32);
    for step in 0..=steps {
        let point = line.at(step as f64 / steps as f64);
        let at = Vec2::new(point.x, point.z);
        let mut held = false;
        for spar in &line.spars {
            held = held || at.distance_to(spar.centre) + half <= spar.radius + TOLERANCE;
        }

        if held || line.outside.as_ref().is_some_and(|outside| outside(at)) {
            continue;
        }

        let mut highest = f64::NEG_INFINITY;
        for &(area, height) in tops {
            if height > highest && area.has_point(at) {
                highest = height;
            }
        }

        if point.y - half < highest + headroom {
            return false;
        }
    }

    true
}

/// The deck a body would jump onto a blocker from; its foot, over none.
pub(crate) fn floor(layout: &ShipLayout, blocker: &ShipBlocker) -> f64 {
    let middle = if blocker.shape == BlockerShape::Cylinder {
        blocker.centre
    } else {
        blocker.area.get_center()
    };
    let mut floor = f64::NEG_INFINITY;
    for platform in &layout.platforms {
        if platform.height <= blocker.bottom + 0.01 && platform.area.has_point(middle) {
            floor = floor.max(platform.height);
        }
    }

    if floor == f64::NEG_INFINITY {
        blocker.bottom
    } else {
        floor
    }
}

/// With `standing`, a blocker too tall to jump onto (a charthouse) is cleared, not stood on.
pub(crate) fn tops_under(
    layout: &ShipLayout,
    rules: &BrawlRules,
    from: Vec3,
    to: Vec3,
    standing: bool,
    spars: &[&ShipBlocker],
) -> Vec<(Rect2, f64)> {
    let reach = rules.body_radius;
    let under = Rect2::from_xywh(
        from.x.min(to.x),
        from.z.min(to.z),
        (from.x - to.x).abs(),
        (from.z - to.z).abs(),
    )
    .grow(reach);
    let mut near = Vec::new();
    let mut add = |area: Rect2, height: f64| {
        let grown = area.grow(reach);
        if grown.intersects(under, true) {
            near.push((grown, height));
        }
    };

    for platform in &layout.platforms {
        add(platform.area, platform.height);
    }

    for ramp in &layout.ramps {
        let along_x = ramp.axis == RampAxis::X;
        let area = ramp.area;
        let run = if along_x { area.size.x } else { area.size.y };
        let slices = 1.max((run / RAMP_SLICE).ceil() as i32);
        for slice in 0..slices {
            let low = run * slice as f64 / slices as f64;
            let high = run * (slice + 1) as f64 / slices as f64;
            let part = if along_x {
                Rect2::from_xywh(
                    area.position.x + low,
                    area.position.y,
                    high - low,
                    area.size.y,
                )
            } else {
                Rect2::from_xywh(
                    area.position.x,
                    area.position.y + low,
                    area.size.x,
                    high - low,
                )
            };
            let top = ramp
                .height_at(part.position.x, part.position.y)
                .max(ramp.height_at(part.end().x, part.end().y));
            add(part, top);
        }
    }

    for blocker in &layout.blockers {
        // A Titanic's 11,000 blockers, each against her decks for every line, cost seconds.
        let area = crate::room_walls::plan_of(blocker);
        if !area.grow(reach).intersects(under, true) {
            continue;
        }

        // A stair's side rail is a railing a body holds to, no top it stands on.
        if index_of(spars, blocker).is_some() || stair_fittings::is_side_rail(layout, blocker) {
            continue;
        }

        let reached = blocker.top - floor(layout, blocker) <= rules.jump_height + rules.step_height;
        add(
            area,
            if standing && !reached {
                blocker.top - (rules.body_height + rules.jump_height)
            } else {
                blocker.top
            },
        );
    }

    near
}

pub(crate) const HOOK: &str = "hook_block";
pub(crate) const AERIAL_WIRE: f64 = 0.02;
pub(crate) const AERIAL_SPREADER: f64 = 0.08;
pub const AERIAL_WIRES: [f64; 4] = [-0.6, -0.2, 0.2, 0.6];
pub const AERIAL_SLACK: f64 = 0.025;
pub(crate) const HALYARD_SLACK: f64 = 0.06;
pub const GOOSENECK_TALL: f64 = 0.16;
pub const LIFT: f64 = 0.03;

pub fn slack(kind: LineKind) -> f64 {
    match kind {
        LineKind::Stay | LineKind::Lift => TAUT,
        LineKind::Aerial => AERIAL_SLACK,
        LineKind::Halyard => HALYARD_SLACK,
        _ => 0.0,
    }
}

pub const YARD: &str = "yard";
pub(crate) const FURL: &str = "furled_sail";
pub(crate) const DEADEYES: &str = "deadeyes";

/// The thickness each part is made at (sails.py).
pub const YARD_MADE: f64 = 0.2;
const FURL_MADE: f64 = 0.32;
