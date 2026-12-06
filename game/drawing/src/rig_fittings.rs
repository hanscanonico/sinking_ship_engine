//! Her rigging over her decks, worked out from her data as the Godot game's
//! DeckWorks.rigging: a signal halyard from each arm of a mast's crosstree (MastFittings)
//! down to its cleat on that side; a stay from a mast's head to the next spar's along
//! her, a mast's or a funnel's, and from mast to mast over what stands between; on a ship
//! of two masts the wireless aerial between their heads, a spreader athwart each; and a
//! cargo derrick on a mast over the hatch it works (DeckFurniture's hatches within
//! DERRICK_NEAR and DERRICK_FAR of it along her, on its line), its boom heeled on a
//! gooseneck band and topped up toward the hatch's middle, its topping lift up to the
//! mast and its runner down to a hook block. Every line keeps a body's height and jump
//! clear over every top a body can stand on under it (`clears`), or it is not drawn: no
//! stay comes down to her deck. Each line is a part of tools/models/rigging.py drawn out
//! from one end to the other and across to its thickness. A ship under sail is rigged as
//! a barque instead (SailRig), its lines and spars drawn the same way. Drawn only (D6)
//! (Unity's `RigFittings`).
//!
//! A line hangs (ADR 0025): it sags under the straight run between its ends by its kind's
//! slack (`slack`) of how far apart they are across her plan — her stays set up taut, her
//! aerial's light wire and her halyards' rope slack, a runner plumb under its hook — as a
//! parabola (a catenary this shallow is one), drawn as a few straight pieces along it
//! (`places`); it hangs less where hanging so low would come into a body's way (`settled`).
//! The client draws a rope's and a wire's pieces as wires (`fittings::WIRES`): never thinner
//! than a pixel.
//!
//! It reads the match's rules (a body's height, jump and radius): `dress` takes them as
//! Unity's did; `dress_by_rules`, the family `ship_fittings::FAMILIES` sets down, reads them
//! off the fittings (`Fittings::with_rules`) and rigs nothing where they were given none.
//!
//! Ported against Unity's: a spar is a blocker of her layout, told apart from another by
//! where it lies in her layout (Unity compared the objects).

use crate::fittings::{cross, Fittings, Kit};
use crate::{deck_furniture, mast_fittings, sail_rig, stair_fittings};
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
pub const HOOK: &str = "hook_block";
pub const BAND: &str = "gooseneck_band";
pub const SPREADER: &str = "aerial_spreader";

const PARTS: [&str; 6] = [ROPE, WIRE, BOOM, HOOK, BAND, SPREADER];

/// The thickness each part is made at (rigging.py), and its mast's for a band.
pub const LINE_MADE: f64 = 0.025;
pub const BOOM_MADE: f64 = 0.14;
pub const BAND_MADE: f64 = 0.2;
pub const SPREADER_MADE: f64 = 0.08;

/// Each line's thickness: a halyard's rope, a stay's wire, an aerial's wire and its spreader.
pub const HALYARD: f64 = 0.025;
pub const STAY: f64 = 0.04;
pub const AERIAL_WIRE: f64 = 0.02;
pub const AERIAL_SPREADER: f64 = 0.08;

/// A halyard is rove through the crosstree's arm this far in from its end, and leads down the
/// mast this far off its face.
pub const HALYARD_INBOARD: f64 = 0.05;
pub const HALYARD_OFF: f64 = 0.06;

/// How far past a mast of MastFittings::MADE_FOR's radius its crosstree's arms reach (masts.py's
/// REACH).
pub const CROSSTREE_REACH: f64 = 1.1;

/// A stay is made fast this far under a mast's top, on its face; on a funnel this far under its top.
pub const STAY_UNDER: f64 = 0.3;
pub const FUNNEL_UNDER: f64 = 0.12;

/// The aerial's spreaders under the mastheads, and its wires either side of her centre line.
pub const AERIAL_UNDER: f64 = 0.8;
pub const AERIAL_WIRES: [f64; 4] = [-0.6, -0.2, 0.2, 0.6];

/// How far a line hangs under the straight run between its ends at its middle, as a share of
/// how far apart they are across her plan: standing wire set up taut, an aerial's light wire
/// and a signal halyard's rope slack.
pub const TAUT: f64 = 0.005;
pub const AERIAL_SLACK: f64 = 0.025;
pub const HALYARD_SLACK: f64 = 0.06;

/// A hanging line is drawn in straight pieces no further off its curve than this, metres, and
/// in no more pieces than MOST_PIECES.
pub const SAG_KEPT: f64 = 0.02;
pub const MOST_PIECES: usize = 12;

/// How many times a line hanging into a body's way is tried hanging half as low, before it is
/// drawn straight (`settled`).
pub const EASED: usize = 3;

/// How near the face of a spar it is fixed to a line may come, and how far apart along it its
/// points are tried.
pub const TOLERANCE: f64 = 0.12;
pub const STEP: f64 = 0.1;

/// A derrick works a hatch on its mast's line this far fore or aft of it; its boom, its band,
/// its topping and its gear.
pub const DERRICK_NEAR: f64 = 3.0;
pub const DERRICK_FAR: f64 = 12.0;
pub const DERRICK: f64 = 0.14;
pub const GOOSENECK_OUT: f64 = 0.05;
pub const GOOSENECK_TALL: f64 = 0.16;
pub const DERRICK_TOPPED: f64 = 25.0;
pub const LIFT_UNDER: f64 = 0.6;
pub const LIFT: f64 = 0.03;
pub const RUNNER: f64 = 0.025;
pub const HOOK_TALL: f64 = 0.25;
pub const HOOK_THICK: f64 = 0.12;

/// How long a slice of a stair's run is taken as one top, as high as its upper end.
pub const RAMP_SLICE: f64 = 0.25;

/// Where on her plan no body stands for a line to keep clear of — outboard of her rail.
pub type Outside<'a> = Arc<dyn Fn(Vec2) -> bool + Send + Sync + 'a>;

/// One line of her rigging: from one point of her ship space to another, so thick, as a part,
/// fixed to its spars.
#[derive(Clone)]
pub struct Line<'a> {
    pub from: Vec3,
    pub to: Vec3,
    pub thickness: f64,
    pub part: &'static str,
    pub kind: &'static str,
    pub spars: Vec<&'a ShipBlocker>,
    /// Where on her plan no body stands for the line to keep clear of — outboard of her rail
    /// —, or None.
    pub outside: Option<Outside<'a>>,
    /// How far it hangs under the straight run between its ends at its middle, metres.
    pub sag: f64,
}

impl<'a> Line<'a> {
    /// A line of a part between two points, so thick, of no kind, fixed to no spar, straight.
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
        }
    }

    /// The point a share of the way along it, from its first end (0) to its other (1), as it
    /// hangs: a parabola under the straight run, `sag` under it at its middle.
    pub fn at(&self, share: f64) -> Vec3 {
        let straight = self.from + ((self.to - self.from) * share);
        straight - Vec3::new(0.0, 4.0 * self.sag * share * (1.0 - share), 0.0)
    }
}

/// How far a line between two points hangs at its middle, a share `slack` of how far apart
/// they are across her plan: a line straight up and down hangs straight.
pub fn hang(from: Vec3, to: Vec3, slack: f64) -> f64 {
    let (x, z) = (to.x - from.x, to.z - from.z);
    slack * ((x * x) + (z * z)).sqrt()
}

/// How slack a line of a kind of hers hangs (`hang`): her stays and a derrick's topping lift
/// taut, her aerial's wires and her signal halyards slack, the rest (a derrick's runner plumb
/// under its hook, the spreaders and spars) straight.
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

/// Her rigging set down, by the rules given; a ship under sail's, SailRig's.
pub fn dress(fittings: &mut Fittings, rules: &BrawlRules) {
    if !has(fittings.kit()) || !fittings.kit().has(mast_fittings::CROSSTREE) {
        return;
    }

    if sail_rig::under_sail(fittings.layout()) {
        sail_rig::dress(fittings, rules);
        return;
    }

    for line in lines(fittings.shared(), rules) {
        for at in places(&line) {
            fittings.add(line.part, at, false);
        }
    }
}

/// How many straight pieces a line is drawn in: one where it hangs straight, else enough that
/// none stands further than SAG_KEPT off its curve (a parabola's chord in n stands its sag over
/// n² off it), at most MOST_PIECES. A spar is never bent.
pub fn pieces(line: &Line) -> usize {
    if line.sag <= SAG_KEPT || (line.part != ROPE && line.part != WIRE) {
        return 1;
    }
    ((line.sag / SAG_KEPT).sqrt().ceil() as usize).clamp(1, MOST_PIECES)
}

/// Where each straight piece of a line is set down (`place`), from its first end to its other
/// along the curve it hangs in.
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

/// Her rigging set down by the rules the fittings were given (`Fittings::with_rules`): none
/// where they were given none. The family `ship_fittings::FAMILIES` sets down.
pub fn dress_by_rules(fittings: &mut Fittings) {
    if let Some(rules) = fittings.rules() {
        dress(fittings, rules);
    }
}

/// Where a line's part is set down: its first end at the pivot, its +X drawn out to the other,
/// across to its thickness.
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

/// Whether two spars are the one blocker of her layout.
fn same(a: &ShipBlocker, b: &ShipBlocker) -> bool {
    std::ptr::eq(a, b)
}

fn index_of(spars: &[&ShipBlocker], spar: &ShipBlocker) -> Option<usize> {
    spars.iter().position(|each| same(each, spar))
}

/// Every line of her rigging that clears a body, as the Godot game's rigging; a ship under
/// sail's, SailRig's.
pub fn lines<'a>(shared: &'a Arc<ShipLayout>, rules: &BrawlRules) -> Vec<Line<'a>> {
    let layout: &'a ShipLayout = shared;
    if sail_rig::under_sail(layout) {
        return sail_rig::lines(layout, rules);
    }

    let mut spars: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|blocker| {
            blocker.shape == BlockerShape::Cylinder
                && blocker.name.is_empty()
                && !sail_rig::is_vent(blocker)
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
    // Her deck furniture sorted indoors or out over her whole drawing, as DeckFurniture.Of
    // sorts it of itself.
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

    settled_lines
}

fn exact_tan(degrees: f64) -> f64 {
    SimMath::tan(SimMath::deg_to_rad(degrees))
}

/// Whether every point of a line as it hangs stands within TOLERANCE of the face of a spar it
/// is fixed to, where no body stands (`Line::outside`), or a body's height and jump over every
/// top a body can stand on under it.
pub fn clears(layout: &ShipLayout, rules: &BrawlRules, line: &Line) -> bool {
    let tops = tops_under(layout, rules, line.from, line.to, true, &line.spars);
    clears_tops(rules, &tops, line)
}

/// A line as it hangs where it clears a body (`clears`): hanging half as low where its sag
/// would bring it into a body's way, EASED times, then straight; None where even straight it
/// does not clear. The tops under it are found once: a line hangs straight down from its ends'
/// plan, never out past it.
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

/// The highest deck under a blocker's middle, no higher than its foot: what a body would jump
/// onto it from; its foot, over none.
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

/// Every top a body can stand on whose round reaches over her plan between two points — a
/// deck's, a stair's slice by slice, a blocker's but the spars' and a stair's side rails —
/// grown by a body's radius. Standing, a blocker too tall over its foot for a body's jump to
/// reach — a charthouse on her poop — as only its own top, which a line clears but a body is
/// never on, its height and jump taken off it.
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

    // A stair in slices along its run, each as high as its upper end.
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
        // Only what stands under the line is asked any more of: a Titanic's eleven
        // thousand blockers each went through her stairs and her decks for every line,
        // fifteen seconds of her load (#298).
        let area = if blocker.shape == BlockerShape::Cylinder {
            Rect2::from_xywh(
                blocker.centre.x - blocker.radius,
                blocker.centre.y - blocker.radius,
                blocker.radius * 2.0,
                blocker.radius * 2.0,
            )
        } else {
            blocker.area
        };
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
