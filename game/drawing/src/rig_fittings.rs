//! Her rigging, each line drawn only where it clears a body's height and jump (ADR 0025).

use crate::fittings::Fittings;
use crate::part_kit::Kit;
use crate::rig_line::{
    hang, index_of, same, set_down, settled, slack, tops_under, Line, LineKind, AERIAL_SPREADER,
    AERIAL_WIRE, AERIAL_WIRES, BAND, BOOM, GOOSENECK_TALL, HOOK, LIFT, ROPE, SPREADER, WIRE,
};
use crate::{deck_furniture, mast_fittings, masts, sail_rig, spars, titanic_rig};
use glam::Vec3 as GVec3;
use sim::brawl_rules::BrawlRules;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sim_math::SimMath;
use sim::vec3::Vec3;
use std::sync::Arc;

const PARTS: [&str; 6] = [ROPE, WIRE, BOOM, HOOK, BAND, SPREADER];

pub(crate) const HALYARD: f64 = 0.025;
pub(crate) const STAY: f64 = 0.04;

pub(crate) const HALYARD_INBOARD: f64 = 0.05;
pub(crate) const HALYARD_OFF: f64 = 0.06;

/// Past a mast of MastFittings::MADE_FOR's radius (masts.py's REACH).
pub const CROSSTREE_REACH: f64 = 1.1;

pub(crate) const STAY_UNDER: f64 = 0.3;
pub(crate) const FUNNEL_UNDER: f64 = 0.12;

pub(crate) const AERIAL_UNDER: f64 = 0.8;

/// A derrick works a hatch on its mast's line this far fore or aft of it.
pub(crate) const DERRICK_NEAR: f64 = 3.0;
pub(crate) const DERRICK_FAR: f64 = 12.0;
pub(crate) const DERRICK: f64 = 0.14;
pub(crate) const DERRICK_TOPPED: f64 = 25.0;
pub(crate) const LIFT_UNDER: f64 = 0.6;
pub(crate) const RUNNER: f64 = 0.025;
pub const HOOK_TALL: f64 = 0.25;
pub(crate) const HOOK_THICK: f64 = 0.12;

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings, rules: &BrawlRules) {
    if !has(fittings.kit()) || !fittings.kit().has(mast_fittings::CROSSTREE) {
        return;
    }

    if masts::under_sail(fittings.layout()) {
        sail_rig::dress(fittings, rules);
        return;
    }

    let stacks = spars::stacks(fittings.layout());
    for line in lines(fittings.shared(), rules) {
        set_down(fittings, &line, &stacks);
    }
}

/// The family `ship_fittings::FAMILIES` sets down; none without `Fittings::with_rules`.
pub fn dress_by_rules(fittings: &mut Fittings) {
    if let Some(rules) = fittings.rules() {
        dress(fittings, rules);
    }
}

/// As the Godot game's rigging.
pub fn lines<'a>(shared: &'a Arc<ShipLayout>, rules: &BrawlRules) -> Vec<Line<'a>> {
    let layout: &'a ShipLayout = shared;
    if masts::under_sail(layout) {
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
                && !masts::is_vent(layout, blocker)
        })
        .collect();
    spars.sort_by(|a, b| a.centre.x.total_cmp(&b.centre.x));
    let masts: Vec<&ShipBlocker> = spars
        .iter()
        .copied()
        .filter(|spar| !masts::is_funnel(layout, spar))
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
        crate::sorting::indoors(shared)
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
    kind: LineKind,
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
    let yard = mast.top - ((mast.top - mast.bottom) * masts::CROSSTREE_DOWN);
    let reach =
        (mast.radius / masts::MADE_FOR * (masts::MADE_FOR + CROSSTREE_REACH)) - HALYARD_INBOARD;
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
        make(arm, turn, HALYARD, ROPE, LineKind::Halyard, &[mast]),
        make(
            turn,
            Vec3::new(centre.x, cleat, off),
            HALYARD,
            ROPE,
            LineKind::Halyard,
            &[mast],
        ),
    ]
}

fn stay_between<'a>(layout: &ShipLayout, aft: &'a ShipBlocker, fore: &'a ShipBlocker) -> Line<'a> {
    let end = |spar: &ShipBlocker, sign: f64| {
        let under = if masts::is_funnel(layout, spar) {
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
        LineKind::Stay,
        &[aft, fore],
    )
}

pub(crate) fn aerial<'a>(aft: &'a ShipBlocker, fore: &'a ShipBlocker) -> Vec<Line<'a>> {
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
            LineKind::Spreader,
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
            LineKind::Aerial,
            &[aft, fore],
        ));
    }

    whole(lines, ends)
}

pub(crate) fn whole(mut lines: Vec<Line>, ends: [Vec3; 2]) -> Vec<Line> {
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
            LineKind::Gooseneck,
            &[mast],
        ),
        make(heel, head, DERRICK, BOOM, LineKind::Boom, &[mast]),
        make(head, lift, LIFT, WIRE, LineKind::Lift, &[mast]),
        make(
            head,
            Vec3::new(head.x, hook, head.z),
            RUNNER,
            ROPE,
            LineKind::Runner,
            &[mast],
        ),
        make(
            Vec3::new(head.x, hook, head.z),
            Vec3::new(head.x, hook - HOOK_TALL, head.z),
            HOOK_THICK,
            HOOK,
            LineKind::Hook,
            &[mast],
        ),
    ];
    let mut settled_lines = Vec::with_capacity(lines.len());
    for line in lines {
        if line.kind == LineKind::Gooseneck {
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
