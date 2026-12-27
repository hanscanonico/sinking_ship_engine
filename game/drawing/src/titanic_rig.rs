//! The Titanic's standing rigging and her aerial, where Plate III has them (ADR 0385).

use crate::rig_line::{self, Line, LineKind};
use crate::spars::{self, Funnel, Mast};
use crate::{funnel_dressing, masts, ship_looks};
use sim::brawl_rules::BrawlRules;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

const FORE: usize = 1;
const MAIN: usize = 0;

/// From a mast at a height to her deck on her middle line: metres over her datum, along her.
const STAYS: [(usize, f64, [f64; 2]); 7] = [
    (FORE, 47.2, [129.9, 5.15]),
    (FORE, 37.9, [129.9, 5.15]),
    (FORE, 28.7, [116.9, 5.15]),
    (MAIN, 47.6, [-59.35, 11.05]),
    (MAIN, 38.3, [-59.35, 11.05]),
    (MAIN, 29.0, [-74.9, 11.05]),
    (MAIN, 47.7, [-123.7, 3.5]),
];
/// The same to each of her sides: along her, up, out.
const BACKSTAYS: [(usize, f64, [f64; 3]); 4] = [
    (FORE, 46.5, [77.6, 2.6, 12.05]),
    (FORE, 37.6, [78.0, 2.6, 12.05]),
    (MAIN, 47.6, [-95.3, 1.05, 12.3]),
    (MAIN, 38.3, [-94.6, 1.05, 12.3]),
];
/// A side's ladder of two shrouds up to a mast's hounds.
const SHROUDS: [(usize, f64, [[f64; 3]; 2]); 2] = [
    (FORE, 28.9, [[90.0, 2.6, 12.05], [91.1, 2.6, 12.05]]),
    (MAIN, 29.0, [[-93.1, 1.05, 12.3], [-92.0, 1.05, 12.3]]),
];
/// As a share of how far apart they stand on her side; a ratline to every so many metres up.
const LADDER_NARROWS: f64 = 0.35;
const RATLINES: f64 = 0.4;
const RATLINE: f64 = 0.018;
const STAY: f64 = 0.045;
const SHROUD: f64 = 0.05;
/// A stay's rigging screw at its foot: how long and how thick.
const SCREW: f64 = 0.8;
const SCREW_THICK: f64 = 0.1;

/// A funnel's stays a side, aft to fore: where each leaves its hoop, and lands fore of its foot.
const FUNNEL_STAYS: [[f64; 2]; 6] = [
    [-2.92, -11.1],
    [-1.69, -7.9],
    [-0.5, -2.4],
    [0.71, 2.8],
    [1.95, 8.4],
    [2.92, 12.4],
];
const FUNNEL_STAY: f64 = 0.035;
/// Over the deck a stay lands on, at her side.
const LANDS: f64 = 0.95;

/// Her aerial's four wires run between spreaders here, one wire on from each to its mast.
const AERIAL: [f64; 2] = [48.4, 48.1];
const SPREADERS: [f64; 2] = [-40.3, 78.5];
const SPREADER_DROP: [f64; 2] = [4.1, 0.87];
const BRIDLE: f64 = 1.1;
/// Shares of their length the four hang by between the spreaders, and the one to each mast.
const AERIAL_HANGS: f64 = 0.0164;
const SINGLE_HANGS: f64 = 0.0105;
/// Down to her silent room's roof.
const DOWN_LEADS: [f64; 3] = [40.8, 11.05, -5.2];

/// Her derrick stowed up her foremast's after side: its heel and head, how far off it each stands.
const DERRICK: [f64; 2] = [6.1, 25.5];
const DERRICK_OFF: [f64; 2] = [0.17, 0.5];
const DERRICK_THICK: f64 = 0.27;
/// The bands round the mast its heel turns on and its head is held by, and its lift's.
const DERRICK_BANDS: [f64; 2] = [6.0, 24.9];
const DERRICK_LIFT: f64 = 28.6;

/// How far from its foot a line comes down through where a body may walk (ADR 0385).
const FOOT: f64 = 4.0;

/// None for a ship not rigged as she was.
pub fn lines<'a>(shared: &'a Arc<ShipLayout>, rules: &BrawlRules) -> Option<Vec<Line<'a>>> {
    let layout: &'a ShipLayout = shared;
    ship_looks::of(&layout.resource_name).masts?;
    let masts = spars::masts(layout);
    let [_, _] = masts.as_slice() else {
        return None;
    };
    let mut funnels: Vec<Funnel> = layout
        .blockers
        .iter()
        .filter_map(|blocker| spars::funnel(layout, blocker))
        .collect();
    funnels.sort_by(|a, b| a.axis.foot.x.total_cmp(&b.axis.foot.x));
    let mut lines = Vec::new();
    for (mast, height, [x, y]) in STAYS {
        let foot = Vec3::new(x, y, 0.0);
        stay(&mut lines, &masts[mast], height, foot, STAY, LineKind::Stay);
    }
    for side in [-1.0, 1.0] {
        for (mast, height, [x, y, out]) in BACKSTAYS {
            let foot = Vec3::new(x, y, side * out);
            stay(
                &mut lines,
                &masts[mast],
                height,
                foot,
                STAY,
                LineKind::Backstay,
            );
        }
        for (mast, hounds, feet) in SHROUDS {
            ladder(&mut lines, &masts[mast], hounds, feet, side);
        }
        for funnel in &funnels {
            funnel_stays(&mut lines, layout, funnel, side);
        }
    }
    if let Some(funnel) = funnels.last() {
        lines.push(triatic(&masts[FORE], funnel));
    }
    lines.extend(aerial(&masts));
    lines.extend(derrick(&masts[FORE]));
    let hers: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|blocker| {
            masts::is_funnel(layout, blocker) || spars::mast(layout, blocker).is_some()
        })
        .collect();
    let settled = lines
        .into_iter()
        .map(|line| Line {
            spars: hers.clone(),
            ..line
        })
        .filter_map(|line| rig_line::settled(layout, rules, line))
        .collect();
    Some(settled)
}

fn face(mast: &Mast, height: f64, toward: Vec3) -> Vec3 {
    let at = mast.axis.at(height);
    let way = Vec2::new(toward.x - at.x, toward.z - at.z).normalized();
    let half = mast.thick(height) * 0.5;
    Vec3::new(at.x + way.x * half, height, at.z + way.y * half)
}

fn landing<'a>(foot: Vec3) -> rig_line::Outside<'a> {
    let foot = Vec2::new(foot.x, foot.z);
    Arc::new(move |at: Vec2| at.distance_to(foot) < FOOT)
}

fn wire<'a>(from: Vec3, to: Vec3, thickness: f64, kind: LineKind) -> Line<'a> {
    Line {
        kind,
        sag: rig_line::hang(from, to, rig_line::slack(kind)),
        ..Line::new(from, to, thickness, rig_line::WIRE)
    }
}

/// Down from `head`, a rigging screw at its foot.
fn made_fast<'a>(
    lines: &mut Vec<Line<'a>>,
    head: Vec3,
    foot: Vec3,
    thickness: f64,
    kind: LineKind,
) {
    let along = (head - foot).normalized();
    let screw = foot + along * SCREW;
    let line = wire(screw, head, thickness, kind);
    let screwed = wire(foot, screw, SCREW_THICK, LineKind::Screw);
    lines.extend([line, screwed].map(|line| Line {
        outside: Some(landing(foot)),
        whole: Some([foot, head]),
        ..line
    }));
}

fn stay<'a>(
    lines: &mut Vec<Line<'a>>,
    mast: &Mast,
    height: f64,
    foot: Vec3,
    thickness: f64,
    kind: LineKind,
) {
    made_fast(lines, face(mast, height, foot), foot, thickness, kind);
}

fn ladder<'a>(lines: &mut Vec<Line<'a>>, mast: &Mast, hounds: f64, feet: [[f64; 3]; 2], side: f64) {
    let feet = feet.map(|[x, y, out]| Vec3::new(x, y, side * out));
    let middle = (feet[0] + feet[1]) * 0.5;
    let at = face(
        mast,
        hounds,
        Vec3::new(mast.axis.at(hounds).x, 0.0, middle.z),
    );
    let heads = feet.map(|foot| at + Vec3::new((foot.x - middle.x) * LADDER_NARROWS, 0.0, 0.0));
    for (head, foot) in heads.into_iter().zip(feet) {
        made_fast(lines, head, foot, SHROUD, LineKind::Shroud);
    }
    let rungs = ((hounds - middle.y) / RATLINES) as i32;
    for rung in 1..rungs {
        let share = rung as f64 / rungs as f64;
        let ends = [0, 1].map(|at| feet[at] + (heads[at] - feet[at]) * share);
        lines.push(Line {
            outside: Some(landing(middle)),
            whole: Some([feet[0], heads[0]]),
            ..wire(ends[0], ends[1], RATLINE, LineKind::Ratline)
        });
    }
}

/// Her uppermost deck's edge there, of those as good as her breadth.
fn edge(layout: &ShipLayout, x: f64, side: f64) -> Option<Vec3> {
    let across = layout
        .platforms
        .iter()
        .filter(|deck| deck.area.position.x <= x && deck.area.end().x >= x)
        .map(|deck| {
            let ends = (deck.area.position.y, deck.area.end().y);
            let out = if side > 0.0 { ends.1 } else { ends.0 };
            Vec3::new(x, deck.height, out)
        });
    let widest = across.clone().map(|at| at.z * side).fold(0.0, f64::max);
    across
        .filter(|at| at.z * side > widest * 0.9)
        .max_by(|a, b| {
            a.y.total_cmp(&b.y)
                .then((a.z * side).total_cmp(&(b.z * side)))
        })
}

fn funnel_stays<'a>(lines: &mut Vec<Line<'a>>, layout: &ShipLayout, funnel: &Funnel, side: f64) {
    let height = funnel.black - funnel_dressing::HOOP_UNDER;
    let middle = funnel.axis.at(height);
    for [leaves, lands] in FUNNEL_STAYS {
        let x = funnel.axis.foot.x + lands;
        let Some(at) = edge(layout, x, side) else {
            continue;
        };
        let share = (leaves / funnel.long).clamp(-0.98, 0.98);
        let head = Vec3::new(
            middle.x + share * funnel.long,
            height + share * funnel.long * funnel.axis.rake,
            side * funnel.wide * (1.0 - share * share).sqrt(),
        );
        let foot = Vec3::new(at.x, at.y + LANDS, at.z);
        made_fast(lines, head, foot, FUNNEL_STAY, LineKind::FunnelStay);
    }
}

/// From her foremast to the rim of her first funnel.
fn triatic<'a>(mast: &Mast, funnel: &Funnel) -> Line<'a> {
    let rim = funnel.axis.at(funnel.top - 0.2);
    let to = Vec3::new(
        rim.x + funnel.long,
        rim.y + funnel.long * funnel.axis.rake,
        0.0,
    );
    wire(to, face(mast, 38.2, to), STAY, LineKind::Stay)
}

fn derrick<'a>(mast: &Mast) -> Vec<Line<'a>> {
    let after = |y: f64, off: f64| {
        let at = mast.axis.at(y);
        Vec3::new(at.x - mast.thick(y) * 0.5 - off, y, at.z)
    };
    let [heel, head] = [0, 1].map(|end| after(DERRICK[end], DERRICK_OFF[end]));
    let boom = Line {
        kind: LineKind::Boom,
        ..Line::new(heel, head, DERRICK_THICK, rig_line::BOOM)
    };
    let lift = wire(
        head,
        after(DERRICK_LIFT, 0.0),
        rig_line::LIFT,
        LineKind::Lift,
    );
    let bands = DERRICK_BANDS.map(|y| {
        let ends = [y, y + rig_line::GOOSENECK_TALL].map(|y| mast.axis.at(y));
        let round = mast.thick(y) * 0.5;
        Line {
            kind: LineKind::Gooseneck,
            ..Line::new(ends[0], ends[1], round, rig_line::BAND)
        }
    });
    let foot = mast.axis.foot;
    let whole = |line: Line<'a>| Line {
        outside: Some(landing(foot)),
        whole: Some([foot, foot]),
        ..line
    };
    [boom, lift].into_iter().chain(bands).map(whole).collect()
}

fn aerial<'a>(masts: &[Mast]) -> Vec<Line<'a>> {
    let ends = [MAIN, FORE].map(|which| face(&masts[which], AERIAL[which], Vec3::ZERO));
    let half = rig_line::AERIAL_WIRES[3] * 2.0;
    let bars = [0, 1].map(|end| Vec3::new(SPREADERS[end], ends[end].y - SPREADER_DROP[end], 0.0));
    let mut lines = Vec::new();
    for end in 0..2 {
        let to_mast = if end == 0 { -1.0 } else { 1.0 };
        let apex = bars[end] + Vec3::new(to_mast * BRIDLE, 0.0, 0.0);
        let mut single = wire(ends[end], apex, rig_line::AERIAL_WIRE, LineKind::Aerial);
        single.sag = (ends[end] - apex).length() * SINGLE_HANGS;
        lines.push(single);
        for side in [-1.0, 1.0] {
            let tip = bars[end] + Vec3::new(0.0, 0.0, side * half);
            lines.push(wire(apex, tip, rig_line::AERIAL_WIRE, LineKind::Bridle));
        }
        let across = Vec3::new(0.0, 0.0, half + 0.1);
        lines.push(Line {
            kind: LineKind::Spreader,
            ..Line::new(
                bars[end] - across,
                bars[end] + across,
                rig_line::AERIAL_SPREADER,
                rig_line::SPREADER,
            )
        });
    }
    for at in rig_line::AERIAL_WIRES {
        let out = Vec3::new(0.0, 0.0, at * 2.0);
        let mut line = wire(
            bars[0] + out,
            bars[1] + out,
            rig_line::AERIAL_WIRE,
            LineKind::Aerial,
        );
        line.sag = (bars[1] - bars[0]).length() * AERIAL_HANGS;
        let share = (DOWN_LEADS[0] - SPREADERS[0]) / (SPREADERS[1] - SPREADERS[0]);
        let [x, y, z] = DOWN_LEADS;
        let mut lead = wire(
            Vec3::new(x, y, z + at * 0.2),
            line.at(share),
            rig_line::AERIAL_WIRE,
            LineKind::Lead,
        );
        lead.outside = Some(landing(Vec3::new(x, y, z)));
        lines.push(line);
        lines.push(lead);
    }
    for line in &mut lines {
        line.whole = Some(ends);
    }
    lines
}
