//! A ship under sail rigged as a barque, worked out from her data where the Godot game
//! draws her masts as a steamer's (DeckWorks.rigging; an improvement on it): a ship is
//! under sail when nothing of hers is a funnel and a mast of hers stands SAIL_TALL times
//! her breadth (`under_sail`). Every mast but her aftmost is square-rigged — a top at its
//! lower masthead, five yards fore of it with their sails furled on them and lifts to the
//! mast over each —, her aftmost fore-and-aft — a spanker boom over her poop, a gaff, the
//! sail brailed in to both. Each mast is stayed: lower and topmast shrouds with their
//! ratlines and futtock shrouds, backstays aft of them, each shroud and backstay down to
//! a pair of deadeyes on a channel at her side; stays from each mast's heads forward to
//! the next mast's, and from her foremast's out to a bowsprit and jib-boom over her stem
//! with her headsails furled along them and a bobstay down to her stem. Every line and
//! spar keeps a body's height and jump clear of what a body stands on under it
//! (`rig_fittings::clears`) but where it stands outboard of the rail a body is kept inside
//! (`Line::outside`): a shroud's foot, a bowsprit. Drawn only (D6): the masts are her data's
//! cylinders, the rest parts of tools/models/sails.py and rigging.py (Unity's `SailRig`).
//!
//! Her lines hang as her steamer sisters' do (`rig_fittings::settled`, ADR 0025), each by its
//! kind's slack here (`slack`): her stays, backstays and bobstay set up taut, her lifts a
//! little slacker; her shrouds straight, the ratlines seized across them standing on them, and
//! her ratlines, futtocks and chain plates straight.
//!
//! It also keeps the few helpers of `MastFittings` and `VentFittings` it reads, which those
//! families take from here.

use crate::fittings::{stand_scaled, Fittings, Kit};
use crate::hull_shape::HullShape;
use crate::mast_fittings;
use crate::rig_fittings::{self, Line, Outside};
use glam::{Mat4, Vec3 as GVec3};
use sim::brawl_rules::BrawlRules;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_fitting::FittingKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

pub const YARD: &str = "yard";
pub(crate) const FURL: &str = "furled_sail";
pub(crate) const TOP: &str = "mast_top";
pub(crate) const DEADEYES: &str = "deadeyes";
pub(crate) const CHANNEL: &str = "channel";

const PARTS: [&str; 5] = [YARD, FURL, TOP, DEADEYES, CHANNEL];

/// The thickness each part is made at (sails.py), and how long its deadeyes are.
pub const YARD_MADE: f64 = 0.2;
pub(crate) const FURL_MADE: f64 = 0.32;
pub const DEADEYE_SPAN: f64 = 0.5;
pub const DEADEYES_THICK: f64 = 0.2;

/// Where up a mast its top stands, and its topgallant masthead, as shares of its height; its
/// crosstrees are MastFittings'.
pub(crate) const TOP_AT: f64 = 0.42;
pub(crate) const TOPGALLANT_AT: f64 = 0.9;

/// How far the top's deck stands over its pivot, and how far out athwart its rim is (sails.py).
pub(crate) const TOP_DECK: f64 = 0.24;
pub const TOP_HALF: f64 = 1.25;

/// Each yard: how far up its mast, its half length over her half-breadth, its thickness and its
/// furled sail's.
pub const YARDS_AT: [f64; 5] = [0.38, 0.5, 0.63, 0.82, 0.92];
pub(crate) const YARDS_REACH: [f64; 5] = [1.85, 1.65, 1.45, 1.1, 0.8];
pub(crate) const COURSE_YARD: f64 = 0.24;
pub(crate) const COURSE_FURL: f64 = 0.38;

/// The shrouds: how many a side, how far apart along her their feet are, and how far forward of
/// the mast the first.
pub const SHROUDS: usize = 4;
pub(crate) const SHROUD_APART: f64 = 0.75;
pub(crate) const SHROUD_LEAD: f64 = 0.4;
pub(crate) const TOPMAST_SHROUDS: usize = 3;

/// How far aft of the mast its backstays' feet are, the first and then each after.
pub(crate) const BACKSTAY_AFT: f64 = 2.9;
pub(crate) const BACKSTAY_APART: f64 = 0.6;

/// The channel: how high over the deck it stands, and how far out of her side its deadeyes are.
pub(crate) const CHANNEL_UP: f64 = 0.8;
pub(crate) const CHANNEL_HIGHEST: f64 = 2.4;

/// How far down her side a chain plate runs from its deadeye, and how thick; how far out of her
/// side the deadeyes stand on their channel, and how far the channel past them. Spread so wide,
/// a shroud is a body's height and jump over her deck at her rail with her channel no higher
/// than her bulwark's top, as a ship's are.
pub(crate) const CHAIN_DOWN: f64 = 1.5;
pub(crate) const CHAIN_THICK: f64 = 0.04;
pub(crate) const DEADEYES_OUT: f64 = 0.5;
pub(crate) const CHANNEL_PAST: f64 = 0.1;

/// How far out of her side the channel part is made (sails.py, CHANNEL_OUT).
pub const CHANNEL_MADE: f64 = 0.35;

/// How far apart ratlines are, and each line's thickness: a shroud, a stay, a ratline, a lift.
pub(crate) const RATLINE_APART: f64 = 0.4;
pub(crate) const SHROUD_THICK: f64 = 0.035;
pub(crate) const STAY_THICK: f64 = 0.04;
pub(crate) const RATLINE_THICK: f64 = 0.016;
pub(crate) const LIFT_THICK: f64 = 0.022;

/// The spanker: its boom's rise aft, thickness and overhang past her taffrail; its gaff's peak,
/// length over the boom's and thickness.
pub(crate) const BOOM_RISE: f64 = 4.0;
pub(crate) const BOOM_THICK: f64 = 0.24;
pub(crate) const BOOM_OVER: f64 = 0.6;
pub(crate) const GAFF_PEAK: f64 = 32.0;
pub(crate) const GAFF_SHARE: f64 = 0.6;
pub(crate) const GAFF_THICK: f64 = 0.2;
pub(crate) const SPANKER_FURL: f64 = 0.3;

/// The bowsprit: its steeve, its reach past her stem and the jib-boom's past it, as shares of
/// her length; their thicknesses.
pub(crate) const STEEVE: f64 = 14.0;
pub(crate) const BOWSPRIT_REACH: f64 = 0.16;
pub(crate) const JIB_BOOM_REACH: f64 = 0.13;
pub const BOWSPRIT_THICK: f64 = 0.42;

/// How far forward of her rail her knightheads stand either side of her bowsprit, and how thick.
pub(crate) const KNIGHTHEAD: f64 = 0.3;
pub(crate) const KNIGHTHEAD_THICK: f64 = 0.2;
pub(crate) const JIB_BOOM_THICK: f64 = 0.24;

/// A part set down whole: its name and place.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

/// A mast at least this many times her breadth carries sail.
pub(crate) const SAIL_TALL: f64 = 2.0;

/// A cylinder this round or more is a funnel, where her structure has no funnel fittings
/// (Unity's `ShipDrawing.FunnelRadius`).
pub(crate) const FUNNEL_RADIUS: f64 = 0.5;

/// A cylinder no taller than this is a vent (Unity's `VentFittings.MastFrom`).
pub(crate) const MAST_FROM: f64 = 5.0;

/// A cylinder taller than this is a mast (Unity's `MastFittings.VentTallest`).
pub(crate) const VENT_TALLEST: f64 = 5.0;

/// Her masts, aft to fore (Unity's `SailRig.Masts`).
pub fn masts(layout: &ShipLayout) -> Vec<&ShipBlocker> {
    let mut masts: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|b| is_mast(layout, b))
        .collect();
    masts.sort_by(|a, b| a.centre.x.total_cmp(&b.centre.x));
    masts
}

/// Whether she goes under sail: no funnel in her structure's fittings nor among her
/// spars, and a mast SailTall times her breadth — a steamer's masts carry signals and
/// derricks, and are not so tall. Her data says nothing of a sail plan, so it is read
/// from her form; the same answer for a piece of her that keeps a mast.
pub fn under_sail(layout: &ShipLayout) -> bool {
    let Some(structure) = &layout.structure else {
        return false;
    };
    if structure
        .fittings
        .iter()
        .any(|f| f.kind == FittingKind::Funnel)
    {
        return false;
    }
    for blocker in &layout.blockers {
        if blocker.shape == BlockerShape::Cylinder
            && blocker.name.is_empty()
            && !is_vent(blocker)
            && is_funnel(layout, blocker)
        {
            return false;
        }
    }
    let breadth = 2.0 * half_breadth(layout, None, f64::NAN, f64::NAN);
    masts(layout)
        .iter()
        .any(|mast| mast.top - mast.bottom >= SAIL_TALL * breadth)
}

/// Her half-breadth at x: her drawn shell's at a height (just under her sheer if NaN) where
/// it is given and stands there; else the widest her sections about x and her platforms over
/// it reach; all of her for an x of NaN.
pub fn half_breadth(layout: &ShipLayout, shell: Option<&HullShape>, x: f64, height: f64) -> f64 {
    if let Some(shell) = shell {
        if !x.is_nan() {
            let y = if height.is_nan() {
                shell.sheer(x) - 0.05
            } else {
                height
            };
            let at = shell.breadth(x, y, 1);
            if !at.is_nan() {
                return at.abs();
            }
        }
    }
    let mut widest: f64 = 0.0;
    if let Some(structure) = &layout.structure {
        for section in &structure.sections {
            if !x.is_nan() && (section.x - x).abs() > section.length * 0.5 {
                continue;
            }
            for point in &section.outline {
                widest = widest.max(point.x.abs());
            }
        }
    }
    for platform in &layout.platforms {
        let area = platform.area;
        if x.is_nan() || (area.position.x <= x && area.end().x >= x) {
            widest = widest.max(area.position.y.abs()).max(area.end().y.abs());
        }
    }
    widest
}

/// Whether a blocker is a vent: a cylinder narrower than a funnel, no taller than MastFrom
/// and no named piece of her gear (Unity's `VentFittings.IsVent`).
pub(crate) fn is_vent(blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Cylinder
        && blocker.radius < FUNNEL_RADIUS
        && blocker.top - blocker.bottom <= MAST_FROM
        && blocker.name.is_empty()
}

/// Whether a blocker is a mast: a tall cylinder that is no funnel (IsFunnel) and no piece of
/// her gear (Unity's `MastFittings.IsMast`).
pub fn is_mast(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Cylinder
        && !is_funnel(layout, blocker)
        && blocker.top - blocker.bottom > VENT_TALLEST
        && blocker.name.is_empty()
}

/// Whether a cylinder of hers is a funnel, as the Godot game's ShipArt.is_funnel: one a
/// Funnel fitting of her structure stands on, where her structure has any — the liner's
/// mainmast is as stout as a small ship's funnel —, else one FunnelRadius round or more
/// (Unity's `MastFittings.IsFunnel`).
pub(crate) fn is_funnel(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let mut fitted = false;
    if let Some(structure) = &layout.structure {
        for fitting in &structure.fittings {
            if fitting.kind != FittingKind::Funnel {
                continue;
            }
            fitted = true;
            let centre: Vec2 = blocker.centre;
            if (fitting.base.x - centre.x).abs() <= blocker.radius
                && (fitting.base.z - centre.y).abs() <= blocker.radius
            {
                return true;
            }
        }
    }
    !fitted && blocker.radius >= FUNNEL_RADIUS
}

/// Her rig's lines and spars, each that clears a body.
pub fn lines<'a>(layout: &'a ShipLayout, rules: &BrawlRules) -> Vec<Line<'a>> {
    let shell = match &layout.structure {
        Some(structure) if structure.sections.len() > 1 => Some(HullShape::of(layout)),
        _ => None,
    };
    rig(layout, rules, shell.as_ref(), None)
}

/// Her rig set down: its lines and spars, her tops and her channels.
pub fn dress(fittings: &mut Fittings, rules: &BrawlRules) {
    if !has(fittings.kit()) {
        return;
    }

    let mut whole = Vec::new();
    let survey = std::sync::Arc::clone(fittings.survey());
    for line in rig(fittings.layout(), rules, survey.shell(), Some(&mut whole)) {
        for at in rig_fittings::places(&line) {
            fittings.add(line.part, at, false);
        }
    }

    for placed in whole {
        fittings.add(placed.part, placed.place, false);
    }
}

fn rig<'a>(
    layout: &'a ShipLayout,
    rules: &BrawlRules,
    shell: Option<&HullShape>,
    mut whole: Option<&mut Vec<Placed>>,
) -> Vec<Line<'a>> {
    let mut lines = Vec::new();
    let masts = masts(layout);
    if masts.is_empty() {
        return lines;
    }

    let mut all = Vec::new();
    for (index, &mast) in masts.iter().enumerate() {
        let square = masts.len() > 1 && index > 0;
        standing(layout, rules, shell, mast, &mut all, whole.as_deref_mut());
        if square {
            yards(layout, shell, mast, &mut all);
        } else {
            spanker(layout, rules, mast, &mut all);
        }
    }

    for index in 0..masts.len() - 1 {
        stays(layout, rules, masts[index], masts[index + 1], &mut all);
    }

    if let Some(shell) = shell {
        if !shell.torn_fore {
            bowsprit(layout, rules, shell, masts[masts.len() - 1], &mut all);
        }
    }

    for line in all {
        lines.extend(rig_fittings::settled(layout, rules, line));
    }

    lines
}

/// A yard's lift hangs this slack (`rig_fittings::hang`): a running line, slacker than her
/// standing wire (`rig_fittings::TAUT`).
pub(crate) const LIFT_SLACK: f64 = 0.012;

/// How slack a line of a kind of hers hangs: her stays, backstays and bobstay taut, her lifts
/// a little slacker, the rest straight (the module's notes).
pub fn slack(kind: &str) -> f64 {
    match kind {
        "stay" | "backstay" | "bobstay" => rig_fittings::TAUT,
        "lift" => LIFT_SLACK,
        _ => 0.0,
    }
}

fn make<'a>(
    from: Vec3,
    to: Vec3,
    thickness: f64,
    part: &'static str,
    kind: &'static str,
    mast: &'a ShipBlocker,
    outside: Option<&Outside<'a>>,
) -> Line<'a> {
    Line {
        from,
        to,
        thickness,
        part,
        kind,
        spars: vec![mast],
        outside: outside.cloned(),
        sag: rig_fittings::hang(from, to, slack(kind)),
    }
}

fn level(mast: &ShipBlocker, share: f64) -> f64 {
    mast.bottom + ((mast.top - mast.bottom) * share)
}

fn crosstree(mast: &ShipBlocker) -> f64 {
    level(mast, 1.0 - mast_fittings::CROSSTREE_DOWN)
}

/// The height of the highest deck under a point of her plan; none, at the given height.
fn deck_at(layout: &ShipLayout, x: f64, z: f64, none: f64) -> f64 {
    let mut highest = f64::NEG_INFINITY;
    for platform in &layout.platforms {
        if platform.area.has_point(Vec2::new(x, z)) {
            highest = highest.max(platform.height);
        }
    }

    if highest == f64::NEG_INFINITY {
        none
    } else {
        highest
    }
}

/// Where a body is kept inside her on a side: past the railing that side has along her at a
/// point's x — nothing stands there for a line to keep clear of. No railing, no such place.
fn outboard_of(layout: &ShipLayout, side: f64) -> Outside<'_> {
    Arc::new(move |at: Vec2| {
        let mut rail = f64::INFINITY;
        for railing in &layout.railings {
            if (railing.from.y - railing.to.y).abs() > 1e-6 || railing.from.y * side <= 0.0 {
                continue;
            }

            let low = railing.from.x.min(railing.to.x);
            let high = railing.from.x.max(railing.to.x);
            if at.x >= low && at.x <= high {
                rail = rail.min(railing.from.y.abs());
            }
        }

        at.y * side >= rail
    })
}

/// A mast's top, shrouds, ratlines, futtock shrouds and backstays either side, on their channels.
fn standing<'a>(
    layout: &'a ShipLayout,
    rules: &BrawlRules,
    shell: Option<&HullShape>,
    mast: &'a ShipBlocker,
    lines: &mut Vec<Line<'a>>,
    mut whole: Option<&mut Vec<Placed>>,
) {
    let centre = mast.centre;
    let radius = mast.radius;
    let top = level(mast, TOP_AT);
    let bow = GVec3::X;
    let starboard = GVec3::Z;
    if let Some(whole) = whole.as_deref_mut() {
        let across = (radius / mast_fittings::MADE_FOR) as f32;
        whole.push(Placed {
            part: TOP,
            place: stand_scaled(
                crate::axes::point(Vec3::new(centre.x, top - TOP_DECK, centre.y)),
                starboard,
                bow,
                GVec3::Y,
                GVec3::new(across, across, 1.0),
            ),
        });
    }

    let deck = mast.bottom;

    // Her feet go no further aft than her deck at her side runs level with the mast's.
    let aftmost = centre.x - BACKSTAY_AFT - BACKSTAY_APART;
    let mut limit = centre.x;
    let breadth = half_breadth(layout, shell, centre.x, deck);
    while limit > aftmost - 0.01
        && (deck_at(layout, limit, breadth - 0.5, deck) - deck).abs() < 0.05
        && (deck_at(layout, limit, -(breadth - 0.5), deck) - deck).abs() < 0.05
    {
        limit -= 0.05;
    }

    let shift = 0.0f64.max((limit + 0.25) - aftmost);
    let mut feet = Vec::new();
    for index in 0..SHROUDS {
        feet.push(
            centre.x + SHROUD_LEAD
                - (index as f64 * (SHROUD_APART - (shift / (SHROUDS as f64 + 1.0)))),
        );
    }

    let backs = [
        centre.x - BACKSTAY_AFT + shift,
        centre.x - BACKSTAY_AFT - BACKSTAY_APART + shift,
    ];

    // The channels as low over her deck as lets every shroud and backstay clear a body inside
    // her rail.
    let mut channel = deck + CHANNEL_UP;
    while channel < deck + CHANNEL_HIGHEST {
        let mut tried = Vec::new();
        for side in [-1.0, 1.0] {
            side_of(
                layout, shell, mast, side, channel, &feet, &backs, &mut tried, None,
            );
        }

        if tried.iter().all(|line| {
            (line.kind != "shroud" && line.kind != "backstay")
                || rig_fittings::settled(layout, rules, line.clone()).is_some()
        }) {
            break;
        }

        channel += 0.05;
    }

    for side in [-1.0, 1.0] {
        side_of(
            layout,
            shell,
            mast,
            side,
            channel,
            &feet,
            &backs,
            lines,
            whole.as_deref_mut(),
        );
    }
}

/// A mast's standing rigging on a side, its channel so high (Unity's `Side`).
#[allow(clippy::too_many_arguments)]
fn side_of<'a>(
    layout: &'a ShipLayout,
    shell: Option<&HullShape>,
    mast: &'a ShipBlocker,
    side: f64,
    channel: f64,
    feet: &[f64],
    backs: &[f64],
    lines: &mut Vec<Line<'a>>,
    whole: Option<&mut Vec<Placed>>,
) {
    let centre = mast.centre;
    let radius = mast.radius;
    let top = level(mast, TOP_AT);
    let cross = crosstree(mast);
    let topgallant = level(mast, TOPGALLANT_AT);
    let bow = GVec3::X;
    let outside = outboard_of(layout, side);
    let fore = feet[0] + 0.4;
    let aft = backs[1] - 0.3;
    let plank = half_breadth(layout, shell, centre.x, channel);
    if let Some(whole) = whole {
        let at = crate::axes::point(Vec3::new(aft, channel, centre.y + (side * plank)));
        let outward = crate::axes::point(Vec3::new(0.0, 0.0, side));
        whole.push(Placed {
            part: CHANNEL,
            place: stand_scaled(
                at,
                bow,
                outward,
                GVec3::Y,
                GVec3::new(
                    (fore - aft) as f32,
                    ((DEADEYES_OUT + CHANNEL_PAST) / CHANNEL_MADE) as f32,
                    1.0,
                ),
            ),
        });
    }

    let foot = |x: f64| Vec3::new(x, channel, centre.y + (side * (plank + DEADEYES_OUT)));

    let shroud = |lines: &mut Vec<Line<'a>>, head: Vec3, x: f64, kind: &'static str| {
        let foot = foot(x);
        let up = (head - foot).normalized() * DEADEYE_SPAN;
        lines.push(make(
            foot,
            foot + up,
            DEADEYES_THICK,
            DEADEYES,
            "deadeyes",
            mast,
            Some(&outside),
        ));
        lines.push(make(
            foot + up,
            head,
            SHROUD_THICK,
            rig_fittings::WIRE,
            kind,
            mast,
            Some(&outside),
        ));

        // Its chain plate in to her side under the channel's edge and down it, on her drawn
        // plating.
        let low = channel - CHAIN_DOWN;
        let edge = Vec3::new(x, channel - 0.1, centre.y + (side * (plank + 0.04)));
        let bolt = Vec3::new(
            x,
            low,
            centre.y + (side * (half_breadth(layout, shell, x, low) + 0.03)),
        );
        lines.push(make(
            foot,
            edge,
            CHAIN_THICK,
            rig_fittings::WIRE,
            "chain",
            mast,
            Some(&outside),
        ));
        lines.push(make(
            edge,
            bolt,
            CHAIN_THICK,
            rig_fittings::WIRE,
            "chain",
            mast,
            Some(&outside),
        ));
    };

    // The lower shrouds from under the top, a ratline across them every so often.
    let mut heads = Vec::new();
    for index in 0..SHROUDS {
        let head = Vec3::new(
            centre.x + ((1.5 - index as f64) * 0.12),
            top - 0.35,
            centre.y + (side * radius),
        );
        heads.push(head);
        shroud(lines, head, feet[index], "shroud");
    }

    let first_foot = foot(feet[0]);
    let last_foot = foot(feet[SHROUDS - 1]);
    let along = |from: Vec3, to: Vec3, height: f64| {
        from + ((to - from) * ((height - from.y) / (to.y - from.y)))
    };

    let mut height = channel + DEADEYE_SPAN + RATLINE_APART;
    while height < top - 0.9 {
        lines.push(make(
            along(first_foot, heads[0], height),
            along(last_foot, heads[SHROUDS - 1], height),
            RATLINE_THICK,
            rig_fittings::WIRE,
            "ratline",
            mast,
            Some(&outside),
        ));
        height += RATLINE_APART;
    }

    // The topmast shrouds from under the crosstrees to the top's rim, the futtock shrouds
    // under it.
    let mut rim = Vec::new();
    let mut under = Vec::new();
    for index in 0..TOPMAST_SHROUDS {
        let index = index as f64;
        let at = Vec3::new(
            centre.x + 0.3 - (index * 0.35),
            top + 0.04,
            centre.y + (side * (TOP_HALF - 0.08) * radius / mast_fittings::MADE_FOR),
        );
        let head = Vec3::new(
            centre.x + ((1.0 - index) * 0.1),
            cross - 0.3,
            centre.y + (side * radius),
        );
        rim.push(at);
        under.push(head);
        lines.push(make(
            at,
            head,
            SHROUD_THICK * 0.8,
            rig_fittings::WIRE,
            "topmast shroud",
            mast,
            None,
        ));
        lines.push(make(
            at,
            Vec3::new(
                centre.x + ((1.0 - index) * 0.12),
                top - 1.4,
                centre.y + (side * radius),
            ),
            SHROUD_THICK * 0.8,
            rig_fittings::WIRE,
            "futtock",
            mast,
            None,
        ));
    }

    let mut height = top + 0.04 + RATLINE_APART;
    while height < cross - 1.0 {
        lines.push(make(
            along(rim[0], under[0], height),
            along(rim[TOPMAST_SHROUDS - 1], under[TOPMAST_SHROUDS - 1], height),
            RATLINE_THICK,
            rig_fittings::WIRE,
            "ratline",
            mast,
            None,
        ));
        height += RATLINE_APART;
    }

    // The backstays from the topmast's and the topgallant's heads, aft of the shrouds.
    shroud(
        lines,
        Vec3::new(
            centre.x - radius,
            cross - 0.2,
            centre.y + (side * radius * 0.5),
        ),
        backs[0],
        "backstay",
    );
    shroud(
        lines,
        Vec3::new(
            centre.x - radius,
            topgallant,
            centre.y + (side * radius * 0.5),
        ),
        backs[1],
        "backstay",
    );
}

/// A square-rigged mast's yards, each sail furled on it, and their lifts.
fn yards<'a>(
    layout: &ShipLayout,
    shell: Option<&HullShape>,
    mast: &'a ShipBlocker,
    lines: &mut Vec<Line<'a>>,
) {
    let centre = mast.centre;
    let breadth = half_breadth(layout, shell, centre.x, f64::NAN);
    for index in 0..YARDS_AT.len() {
        let share = YARDS_REACH[index] / YARDS_REACH[0];
        let height = level(mast, YARDS_AT[index]);
        let half = breadth * YARDS_REACH[index];
        let thick = COURSE_YARD * share.max(0.5);
        let furl = COURSE_FURL * share.max(0.45);
        let x = centre.x + mast.radius + (thick * 0.5);
        lines.push(make(
            Vec3::new(x, height, centre.y - half),
            Vec3::new(x, height, centre.y + half),
            thick,
            YARD,
            "yard",
            mast,
            None,
        ));
        let on = height + (thick * 0.5) + (furl * 0.35);
        lines.push(make(
            Vec3::new(x + 0.03, on, centre.y - (half * 0.9)),
            Vec3::new(x + 0.03, on, centre.y + (half * 0.9)),
            furl,
            FURL,
            "furled",
            mast,
            None,
        ));

        // Its lifts up to the mast under the next yard, or under the truck.
        let over = if index + 1 < YARDS_AT.len() {
            level(mast, YARDS_AT[index + 1]) - 0.4
        } else {
            mast.top - 0.3
        };
        for side in [-1.0, 1.0] {
            lines.push(make(
                Vec3::new(x, height, centre.y + (side * (half - 0.15))),
                Vec3::new(
                    centre.x + mast.radius,
                    over,
                    centre.y + (side * mast.radius * 0.5),
                ),
                LIFT_THICK,
                rig_fittings::WIRE,
                "lift",
                mast,
                None,
            ));
        }
    }
}

/// A fore-and-aft mast's spanker: a boom as low as clears a body and aft past her taffrail, a
/// gaff, the sail brailed in.
fn spanker<'a>(
    layout: &ShipLayout,
    rules: &BrawlRules,
    mast: &'a ShipBlocker,
    lines: &mut Vec<Line<'a>>,
) {
    let centre = mast.centre;
    let mut stern = f64::INFINITY;
    for platform in &layout.platforms {
        stern = stern.min(platform.area.position.x);
    }

    let end = stern - BOOM_OVER;
    let heel = centre.x - mast.radius;
    if end >= heel - 1.0 {
        return;
    }

    let length = heel - end;
    let rise = length * (BOOM_RISE * std::f64::consts::PI / 180.0).tan();
    let top = level(mast, TOP_AT);
    let mut boom: Option<Line<'a>> = None;
    let mut low = mast.bottom + rules.body_height + rules.jump_height;
    while low < top - 2.0 {
        let tried = make(
            Vec3::new(heel, low, centre.y),
            Vec3::new(end, low + rise, centre.y),
            BOOM_THICK,
            rig_fittings::BOOM,
            "spanker boom",
            mast,
            None,
        );
        if rig_fittings::clears(layout, rules, &tried) {
            boom = Some(tried);
            break;
        }

        low += 0.1;
    }

    let Some(boom) = boom else {
        return;
    };

    let (boom_from, boom_to) = (boom.from, boom.to);
    lines.push(boom);
    let jaws = (top - 0.5).max(boom_from.y + 3.0);
    let gaff = length * GAFF_SHARE;
    let peak = GAFF_PEAK * std::f64::consts::PI / 180.0;
    let throat = Vec3::new(heel, jaws, centre.y);
    let tip = Vec3::new(
        heel - (gaff * peak.cos()),
        jaws + (gaff * peak.sin()),
        centre.y,
    );
    lines.push(make(
        throat,
        tip,
        GAFF_THICK,
        rig_fittings::BOOM,
        "gaff",
        mast,
        None,
    ));

    // The sail brailed in under the gaff and along the mast, and furled on the boom's foot.
    let under = Vec3::new(0.0, -(GAFF_THICK * 0.5) - (SPANKER_FURL * 0.4), 0.0);
    lines.push(make(
        throat.lerp(tip, 0.08) + under,
        throat.lerp(tip, 0.92) + under,
        SPANKER_FURL,
        FURL,
        "furled",
        mast,
        None,
    ));
    let luff = Vec3::new(-(mast.radius + (SPANKER_FURL * 0.4)), 0.0, 0.0);
    lines.push(make(
        Vec3::new(centre.x, boom_from.y + 0.4, centre.y) + luff,
        Vec3::new(centre.x, jaws - 0.3, centre.y) + luff,
        SPANKER_FURL * 0.8,
        FURL,
        "furled",
        mast,
        None,
    ));

    // The topping lift from the boom's end up to under the crosstrees.
    lines.push(make(
        boom_to,
        Vec3::new(heel, crosstree(mast) - 0.4, centre.y),
        LIFT_THICK,
        rig_fittings::WIRE,
        "lift",
        mast,
        None,
    ));
}

/// The stays from a mast's heads forward to the next mast's, the lowest as low on it as clears
/// a body.
fn stays<'a>(
    layout: &ShipLayout,
    rules: &BrawlRules,
    aft: &'a ShipBlocker,
    fore: &'a ShipBlocker,
    lines: &mut Vec<Line<'a>>,
) {
    let from = |height: f64| Vec3::new(aft.centre.x + aft.radius, height, aft.centre.y);
    let to = |height: f64| Vec3::new(fore.centre.x - fore.radius, height, fore.centre.y);
    let stay = |from: Vec3, to: Vec3| {
        let mut stay = make(from, to, STAY_THICK, rig_fittings::WIRE, "stay", aft, None);
        stay.spars.push(fore);
        stay
    };

    let fore_top = level(fore, TOP_AT);
    let lower = from(level(aft, TOP_AT) - 0.3);
    let mut height = fore.bottom + 1.0;
    while height < fore_top - 0.5 {
        if let Some(tried) = rig_fittings::settled(layout, rules, stay(lower, to(height))) {
            lines.push(tried);
            break;
        }

        height += 0.25;
    }

    lines.push(stay(from(crosstree(aft) - 0.25), to(fore_top + 0.3)));
    lines.push(stay(
        from(level(aft, TOPGALLANT_AT)),
        to(crosstree(fore) - 0.1),
    ));
    lines.push(stay(
        from(aft.top - 0.25),
        to(level(fore, TOPGALLANT_AT) - 0.1),
    ));
}

/// Her bowsprit and jib-boom out over her stem, her headsails furled along them, her foremast's
/// stays out to them, the bobstay under.
fn bowsprit<'a>(
    layout: &'a ShipLayout,
    rules: &BrawlRules,
    shell: &HullShape,
    foremast: &'a ShipBlocker,
    lines: &mut Vec<Line<'a>>,
) {
    let stem = shell.stations[shell.stations.len() - 1];
    let length = stem - shell.stations[0];
    let mut deck = f64::NEG_INFINITY;
    let mut foremost = f64::NEG_INFINITY;
    for platform in &layout.platforms {
        if platform.area.end().x > foremost + 1e-6
            || ((platform.area.end().x - foremost).abs() <= 1e-6 && platform.height > deck)
        {
            foremost = platform.area.end().x;
            deck = platform.height;
        }
    }

    // Its heel at her rail across her bow, where a body is kept inside her; none, past her
    // deck's grown edge.
    let mut rail = foremost + rules.body_radius;
    for railing in &layout.railings {
        if (railing.from.x - railing.to.x).abs() <= 1e-6
            && (railing.from.x - foremost).abs() <= 0.05
        {
            rail = railing.from.x;
        }
    }

    if rail >= stem {
        return;
    }

    let outside: Outside<'a> = Arc::new(move |at: Vec2| at.x >= rail - 1e-6);
    let steeve = STEEVE * std::f64::consts::PI / 180.0;
    let way = Vec3::new(steeve.cos(), steeve.sin(), 0.0);
    let sheer = shell.sheer(rail);
    // Its heel over her rail across her bow, not through it, held between knightheads.
    let over = deck
        .max(if sheer.is_nan() { deck } else { sheer })
        .max(deck + rules.railing_height + 0.05);
    let heel = Vec3::new(rail, over + (BOWSPRIT_THICK * 0.5), 0.0);
    let reach = (stem + (length * BOWSPRIT_REACH) - rail) / way.x;
    let cap = heel + (way * reach);
    let spar = |from: Vec3, to: Vec3, thick: f64, part: &'static str, kind: &'static str| {
        make(from, to, thick, part, kind, foremast, Some(&outside))
    };

    lines.push(spar(
        heel,
        cap,
        BOWSPRIT_THICK,
        rig_fittings::BOOM,
        "bowsprit",
    ));
    let head = rail + KNIGHTHEAD;
    let mut foot = shell.sheer(head);
    foot = if foot.is_nan() {
        deck
    } else {
        foot.min(heel.y)
    };
    for side in [-1.0, 1.0] {
        let z = side * ((BOWSPRIT_THICK * 0.5) + (KNIGHTHEAD_THICK * 0.5));
        lines.push(spar(
            Vec3::new(head, foot - 0.3, z),
            Vec3::new(head, heel.y + (BOWSPRIT_THICK * 0.5) + 0.15, z),
            KNIGHTHEAD_THICK,
            rig_fittings::BOOM,
            "knighthead",
        ));
    }

    let lift = Vec3::new(0.0, (BOWSPRIT_THICK + JIB_BOOM_THICK) * 0.5, 0.0);
    let jib_heel = heel.lerp(cap, 0.55) + lift;
    let jib_end = cap + lift + (way * (length * JIB_BOOM_REACH / way.x));
    lines.push(spar(
        jib_heel,
        jib_end,
        JIB_BOOM_THICK,
        rig_fittings::BOOM,
        "jib-boom",
    ));

    // Her headsails furled along the jib-boom and the bowsprit's end.
    let on = Vec3::new(0.0, (JIB_BOOM_THICK * 0.5) + 0.08, 0.0);
    lines.push(spar(
        jib_heel.lerp(jib_end, 0.5) + on,
        jib_heel.lerp(jib_end, 0.95) + on,
        0.2,
        FURL,
        "furled",
    ));
    lines.push(spar(
        jib_heel.lerp(jib_end, 0.05) + on,
        jib_heel.lerp(jib_end, 0.45) + on,
        0.26,
        FURL,
        "furled",
    ));

    // The bobstay from the cap down to her head knee's fore edge (HeadKnee), or her drawn stem,
    // over her waterline; the foremast's stays out.
    let waterline = layout.structure.as_ref().map_or(0.0, |s| s.waterline_y);
    let low = waterline + 0.5;
    let mut cutwater = crate::head_knee::fore_at(shell, waterline, low);
    if cutwater.is_nan() {
        cutwater = stem;
        while cutwater > stem - 8.0 && shell.breadth(cutwater, low, 1).is_nan() {
            cutwater -= 0.05;
        }
    }

    lines.push(spar(
        cap,
        Vec3::new(cutwater, low, 0.0),
        STAY_THICK * 1.5,
        rig_fittings::WIRE,
        "bobstay",
    ));
    let face = Vec3::new(foremast.centre.x + foremast.radius, 0.0, foremast.centre.y);
    lines.push(spar(
        face.with_y(level(foremast, TOP_AT) - 0.3),
        heel.lerp(cap, 0.75),
        STAY_THICK,
        rig_fittings::WIRE,
        "stay",
    ));
    lines.push(spar(
        face.with_y(crosstree(foremast) - 0.25),
        cap + lift,
        STAY_THICK,
        rig_fittings::WIRE,
        "stay",
    ));
    lines.push(spar(
        face.with_y(level(foremast, TOPGALLANT_AT)),
        jib_heel.lerp(jib_end, 0.6),
        STAY_THICK,
        rig_fittings::WIRE,
        "stay",
    ));
    lines.push(spar(
        face.with_y(foremast.top - 0.25),
        jib_end,
        STAY_THICK,
        rig_fittings::WIRE,
        "stay",
    ));
}
