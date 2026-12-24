//! Her rigging, each line drawn only where it clears a body's height and jump (ADR 0025).

use crate::fittings::{cross, Coats, Fittings, Kit, MadeFast};
use crate::spars::{self, Stack};
use crate::{deck_furniture, mast_fittings, sail_rig, stair_fittings, titanic_rig};
use glam::{Mat4, Vec3 as GVec3};
use sim::brawl_rules::BrawlRules;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::RampAxis;
use sim::sim_math::SimMath;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

pub const ROPE: &str = "rig_rope";
pub const WIRE: &str = "rig_wire";
pub const BOOM: &str = "derrick_boom";
pub(crate) const HOOK: &str = "hook_block";
pub const BAND: &str = "gooseneck_band";
pub(crate) const SPREADER: &str = "aerial_spreader";

const PARTS: [&str; 6] = [ROPE, WIRE, BOOM, HOOK, BAND, SPREADER];
pub(crate) const WIRES: &[&str] = &[ROPE, WIRE];

/// The thickness each part is made at (rigging.py); a band's is its mast's.
pub const LINE_MADE: f64 = 0.025;
pub const BOOM_MADE: f64 = 0.14;
pub(crate) const BAND_MADE: f64 = 0.2;
pub const SPREADER_MADE: f64 = 0.08;

pub(crate) const HALYARD: f64 = 0.025;
pub(crate) const STAY: f64 = 0.04;
pub(crate) const AERIAL_WIRE: f64 = 0.02;
pub(crate) const AERIAL_SPREADER: f64 = 0.08;

pub(crate) const HALYARD_INBOARD: f64 = 0.05;
pub(crate) const HALYARD_OFF: f64 = 0.06;

/// Past a mast of MastFittings::MADE_FOR's radius (masts.py's REACH).
pub const CROSSTREE_REACH: f64 = 1.1;

pub(crate) const STAY_UNDER: f64 = 0.3;
pub(crate) const FUNNEL_UNDER: f64 = 0.12;

pub(crate) const AERIAL_UNDER: f64 = 0.8;
pub const AERIAL_WIRES: [f64; 4] = [-0.6, -0.2, 0.2, 0.6];

/// Sag at the middle as a share of the ends' distance across her plan.
pub const TAUT: f64 = 0.005;
pub const AERIAL_SLACK: f64 = 0.025;
pub(crate) const HALYARD_SLACK: f64 = 0.06;

/// Metres a straight piece may stand off a hanging line's curve.
pub const SAG_KEPT: f64 = 0.02;
pub const MOST_PIECES: usize = 12;

/// Times a line in a body's way is tried hanging half as low before it is drawn straight.
pub(crate) const EASED: usize = 3;

/// How near the face of a spar it is fixed to a line may come.
pub const TOLERANCE: f64 = 0.12;
pub const STEP: f64 = 0.1;

/// A derrick works a hatch on its mast's line this far fore or aft of it.
pub(crate) const DERRICK_NEAR: f64 = 3.0;
pub(crate) const DERRICK_FAR: f64 = 12.0;
pub(crate) const DERRICK: f64 = 0.14;
pub const GOOSENECK_TALL: f64 = 0.16;
pub(crate) const DERRICK_TOPPED: f64 = 25.0;
pub(crate) const LIFT_UNDER: f64 = 0.6;
pub const LIFT: f64 = 0.03;
pub(crate) const RUNNER: f64 = 0.025;
pub const HOOK_TALL: f64 = 0.25;
pub(crate) const HOOK_THICK: f64 = 0.12;

/// How long a slice of a stair's run is taken as one top, as high as its upper end.
pub(crate) const RAMP_SLICE: f64 = 0.25;

/// Where on her plan no body stands for a line to keep clear of: outboard of her rail.
pub type Outside<'a> = Arc<dyn Fn(Vec2) -> bool + Send + Sync + 'a>;

#[derive(Clone)]
pub struct Line<'a> {
    pub from: Vec3,
    pub to: Vec3,
    pub thickness: f64,
    pub part: &'static str,
    pub kind: &'static str,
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
            kind: "",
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

pub fn slack(kind: &str) -> f64 {
    match kind {
        "stay" | "lift" => TAUT,
        "aerial" => AERIAL_SLACK,
        "halyard" => HALYARD_SLACK,
        _ => 0.0,
    }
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

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings, rules: &BrawlRules) {
    if !has(fittings.kit()) || !fittings.kit().has(mast_fittings::CROSSTREE) {
        return;
    }

    if sail_rig::under_sail(fittings.layout()) {
        sail_rig::dress(fittings, rules);
        return;
    }

    let stacks = spars::stacks(fittings.layout());
    for line in lines(fittings.shared(), rules) {
        set_down(fittings, &line, &stacks);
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

/// The family `ship_fittings::FAMILIES` sets down; none without `Fittings::with_rules`.
pub fn dress_by_rules(fittings: &mut Fittings) {
    if let Some(rules) = fittings.rules() {
        dress(fittings, rules);
    }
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
        sail_rig::YARD | sail_rig::FURL => {
            thick = (line.thickness
                / if line.part == sail_rig::YARD {
                    sail_rig::YARD_MADE
                } else {
                    sail_rig::FURL_MADE
                }) as f32;
            upright(way, &mut side, &mut other);
        }
        sail_rig::DEADEYES => {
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

    // The model's third axis is Unity's mirrored (fittings::stand): its other way negated.
    Mat4::from_cols(
        (way * drawn).extend(0.0),
        (side * thick).extend(0.0),
        (-other * thick).extend(0.0),
        from.extend(1.0),
    )
}

/// A part's up (+Z in Blender) kept as near her up as its line lets it.
fn upright(way: GVec3, side: &mut GVec3, other: &mut GVec3) {
    let up = GVec3::Y - (way * GVec3::Y.dot(way));
    if up.length_squared() < 1e-6 {
        return;
    }

    *side = up.normalize();
    *other = cross(way, *side);
}

fn same(a: &ShipBlocker, b: &ShipBlocker) -> bool {
    std::ptr::eq(a, b)
}

fn index_of(spars: &[&ShipBlocker], spar: &ShipBlocker) -> Option<usize> {
    spars.iter().position(|each| same(each, spar))
}

/// As the Godot game's rigging.
pub fn lines<'a>(shared: &'a Arc<ShipLayout>, rules: &BrawlRules) -> Vec<Line<'a>> {
    let layout: &'a ShipLayout = shared;
    if sail_rig::under_sail(layout) {
        return sail_rig::lines(layout, rules);
    }
    if let Some(lines) = titanic_rig::lines(shared, rules) {
        return lines;
    }

    let mut spars: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|blocker| {
            blocker.shape == BlockerShape::Cylinder
                && blocker.name.is_empty()
                && !sail_rig::is_vent(layout, blocker)
        })
        .collect();
    spars.sort_by(|a, b| a.centre.x.total_cmp(&b.centre.x));
    let masts: Vec<&ShipBlocker> = spars
        .iter()
        .copied()
        .filter(|spar| !sail_rig::is_funnel(layout, spar))
        .collect();
    let mut lines = Vec::new();
    for &mast in &masts {
        for side in [-1.0, 1.0] {
            lines.extend(halyards(layout, rules, mast, side));
        }
    }

    for index in 0..spars.len().saturating_sub(1) {
        if index_of(&masts, spars[index]).is_some() || index_of(&masts, spars[index + 1]).is_some()
        {
            lines.push(stay_between(layout, spars[index], spars[index + 1]));
        }
    }

    for index in 0..masts.len().saturating_sub(1) {
        let aft = index_of(&spars, masts[index]).expect("a mast is a spar");
        let fore = index_of(&spars, masts[index + 1]).expect("a mast is a spar");
        if fore as i64 - aft as i64 > 1 {
            lines.push(stay_between(layout, masts[index], masts[index + 1]));
        }
    }

    if masts.len() == 2 {
        lines.extend(aerial(masts[0], masts[1]));
    }

    let mut clear: Vec<Line<'a>> = lines
        .into_iter()
        .filter_map(|line| settled(layout, rules, line))
        .collect();
    let mut worked: Vec<(&ShipBlocker, &ShipBlocker)> = Vec::new();
    // Sorted indoors or out over her whole drawing, as DeckFurniture.Of sorts it of itself.
    let indoors = if masts.is_empty() {
        None
    } else {
        crate::ship_drawing::indoors(shared)
    };
    let sorting = indoors
        .as_ref()
        .map(|indoors| indoors.as_ref() as &dyn Fn(GVec3) -> bool);
    for found in deck_furniture::of(layout, sorting) {
        if found.piece != deck_furniture::Piece::Hatch {
            continue;
        }

        let hatch = found.blocker;
        let middle = hatch.area.get_center();
        let mut nearest: Option<&ShipBlocker> = None;
        for &mast in &masts {
            let off = (middle.x - mast.centre.x).abs();
            let on_line =
                hatch.area.position.y <= mast.centre.y && hatch.area.end().y >= mast.centre.y;
            if !on_line || off < DERRICK_NEAR || off > DERRICK_FAR {
                continue;
            }

            if nearest.is_none_or(|nearest| off < (middle.x - nearest.centre.x).abs()) {
                nearest = Some(mast);
            }
        }

        if let Some(nearest) = nearest {
            match worked.iter_mut().find(|(each, _)| same(each, hatch)) {
                Some(pair) => pair.1 = nearest,
                None => worked.push((hatch, nearest)),
            }
        }
    }

    for (hatch, mast) in worked {
        clear.extend(derrick_over(layout, rules, mast, hatch));
    }

    clear
}

fn make<'a>(
    from: Vec3,
    to: Vec3,
    thickness: f64,
    part: &'static str,
    kind: &'static str,
    spars: &[&'a ShipBlocker],
) -> Line<'a> {
    Line {
        from,
        to,
        thickness,
        part,
        kind,
        spars: spars.to_vec(),
        outside: None,
        sag: hang(from, to, slack(kind)),
        whole: None,
    }
}

fn halyards<'a>(
    layout: &ShipLayout,
    rules: &BrawlRules,
    mast: &'a ShipBlocker,
    side: f64,
) -> Vec<Line<'a>> {
    let centre = mast.centre;
    let yard = mast.top - ((mast.top - mast.bottom) * mast_fittings::CROSSTREE_DOWN);
    let reach = (mast.radius / mast_fittings::MADE_FOR
        * (mast_fittings::MADE_FOR + CROSSTREE_REACH))
        - HALYARD_INBOARD;
    let arm = Vec3::new(centre.x, yard, centre.y + (side * reach));
    let off = centre.y + (side * (mast.radius + HALYARD_OFF));
    let tops = tops_under(
        layout,
        rules,
        arm,
        Vec3::new(centre.x, arm.y, off),
        false,
        &[mast],
    );
    let mut under = f64::NEG_INFINITY;
    for &(_, height) in &tops {
        under = under.max(height);
    }

    let cleat = mast.bottom + mast_fittings::CLEAT;
    let lead = (under + rules.body_height + rules.jump_height + (HALYARD * 0.5)).max(cleat);
    if lead >= yard {
        return Vec::new();
    }

    let turn = Vec3::new(centre.x, lead, off);
    vec![
        make(arm, turn, HALYARD, ROPE, "halyard", &[mast]),
        make(
            turn,
            Vec3::new(centre.x, cleat, off),
            HALYARD,
            ROPE,
            "halyard",
            &[mast],
        ),
    ]
}

fn stay_between<'a>(layout: &ShipLayout, aft: &'a ShipBlocker, fore: &'a ShipBlocker) -> Line<'a> {
    let end = |spar: &ShipBlocker, sign: f64| {
        let under = if sail_rig::is_funnel(layout, spar) {
            FUNNEL_UNDER
        } else {
            STAY_UNDER
        };
        Vec3::new(
            spar.centre.x + (sign * spar.radius),
            spar.top - under,
            spar.centre.y,
        )
    };

    make(
        end(aft, 1.0),
        end(fore, -1.0),
        STAY,
        WIRE,
        "stay",
        &[aft, fore],
    )
}

fn aerial<'a>(aft: &'a ShipBlocker, fore: &'a ShipBlocker) -> Vec<Line<'a>> {
    let end = |spar: &ShipBlocker, sign: f64| {
        Vec3::new(
            spar.centre.x + (sign * (spar.radius + (AERIAL_SPREADER * 0.5))),
            spar.top - AERIAL_UNDER,
            spar.centre.y,
        )
    };

    let ends = [end(aft, 1.0), end(fore, -1.0)];
    let mut lines = Vec::new();
    let span = AERIAL_WIRES[AERIAL_WIRES.len() - 1] + AERIAL_SPREADER;
    for at in ends {
        let across = Vec3::new(0.0, 0.0, span);
        lines.push(make(
            at - across,
            at + across,
            AERIAL_SPREADER,
            SPREADER,
            "spreader",
            &[aft, fore],
        ));
    }

    for wire in AERIAL_WIRES {
        let across = Vec3::new(0.0, -AERIAL_SPREADER, wire);
        lines.push(make(
            ends[0] + across,
            ends[1] + across,
            AERIAL_WIRE,
            WIRE,
            "aerial",
            &[aft, fore],
        ));
    }

    whole(lines, ends)
}

fn whole(mut lines: Vec<Line>, ends: [Vec3; 2]) -> Vec<Line> {
    for line in &mut lines {
        line.whole = Some(ends);
    }
    lines
}

fn derrick_over<'a>(
    layout: &ShipLayout,
    rules: &BrawlRules,
    mast: &'a ShipBlocker,
    hatch: &ShipBlocker,
) -> Vec<Line<'a>> {
    let middle = hatch.area.get_center();
    let toward = (middle - mast.centre) / (middle - mast.centre).length();
    let face = mast.centre + (toward * mast.radius);
    let headroom = rules.body_height + rules.jump_height;
    let mut under = f64::NEG_INFINITY;
    for (_, height) in tops_under(
        layout,
        rules,
        Vec3::new(face.x, 0.0, face.y),
        Vec3::new(middle.x, 0.0, middle.y),
        false,
        &[mast],
    ) {
        under = under.max(height);
    }

    let band = under + headroom;
    let heel = Vec3::new(face.x, band + (DERRICK * 0.5), face.y);
    let reach = face.distance_to(middle);
    let head = Vec3::new(
        middle.x,
        heel.y + (reach * exact_tan(DERRICK_TOPPED)),
        middle.y,
    );
    let lift = Vec3::new(face.x, mast.top - LIFT_UNDER, face.y);
    if head.y >= lift.y {
        return Vec::new();
    }

    let hook = under + headroom + HOOK_TALL + HOOK_THICK;
    let axis = Vec3::new(mast.centre.x, 0.0, mast.centre.y);
    let lines = vec![
        make(
            axis + Vec3::new(0.0, band, 0.0),
            axis + Vec3::new(0.0, band + GOOSENECK_TALL, 0.0),
            mast.radius,
            BAND,
            "gooseneck",
            &[mast],
        ),
        make(heel, head, DERRICK, BOOM, "boom", &[mast]),
        make(head, lift, LIFT, WIRE, "lift", &[mast]),
        make(
            head,
            Vec3::new(head.x, hook, head.z),
            RUNNER,
            ROPE,
            "runner",
            &[mast],
        ),
        make(
            Vec3::new(head.x, hook, head.z),
            Vec3::new(head.x, hook - HOOK_TALL, head.z),
            HOOK_THICK,
            HOOK,
            "hook",
            &[mast],
        ),
    ];
    let mut settled_lines = Vec::with_capacity(lines.len());
    for line in lines {
        if line.kind == "gooseneck" {
            settled_lines.push(line);
            continue;
        }

        match settled(layout, rules, line) {
            Some(line) => settled_lines.push(line),
            None => return Vec::new(),
        }
    }

    whole(settled_lines, [axis, axis])
}

fn exact_tan(degrees: f64) -> f64 {
    SimMath::tan(SimMath::deg_to_rad(degrees))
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
fn floor(layout: &ShipLayout, blocker: &ShipBlocker) -> f64 {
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
fn tops_under(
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
