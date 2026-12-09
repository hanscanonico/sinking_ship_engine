//! The eye's headroom over every place a seat stands on her stairs and decks (ADR 0054): the
//! eye stands `EYE_HEIGHT` over the feet and sees nothing nearer than `NEAR`, so wherever a
//! deck's slab, a stair or a blocker is drawn lower than that over a floor a body walks, the
//! camera goes through it. Every ship in `data/ships/` is walked: each stair densely along and
//! across, and each deck under whatever is over it, wherever a body stands there: the sim's own
//! headroom leaves it room to stand, not crawl, and nothing it is held out of stands there.
//! A crawler's eye is a matter of the view's (it stands `EYE_HEIGHT` over the feet whatever
//! the body's height), not of her data: crawl spaces are left out of the list, and the soak's
//! and the replay checker's eye check report them as they happen.
//!
//! A ratchet: the data still has such places, from the Unity reference, and changing the data
//! is a decision of its own. `eye_headroom_known.txt` lists them, each with its worst
//! headroom; the test fails on a place not listed, on one worse than listed, and on a listed
//! one that no longer offends, so the list only shrinks. On a failure the list as it is now is
//! written beside the target folder (`target/eye_headroom_found.txt`).

mod common;

use common::deck;
use sim::eye_clearance::{
    footprint, solids, EyeRoom, Overhead, Solid, EYE_HEIGHT, NEEDED, STAIR_DEPTH,
};
use sim::ship_blocker::BlockerShape;
use sim::ship_ramp::RampAxis;
use sim::sim_math::SimMath;
use sim::{BrawlRules, ShipLayout, Surfaces, Vec3};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

/// How far apart a stair is sampled along its run and across it, in metres.
const ALONG: f64 = 0.05;
const ACROSS: f64 = 0.1;
/// How far in from a stair's sides, and from a deck's overlap's edges, samples stand: a wall
/// flush with the edge is beside the place, not over it.
const INSET: f64 = 0.01;
/// How far apart a deck is sampled under what is over it.
const DECK_STEP: f64 = 0.1;

/// A place where the eye has too little room: its worst point.
#[derive(Clone, Debug)]
struct Offender {
    headroom: f64,
    over: String,
    at: String,
}

/// `(ship, "ramp 20")` to its worst point.
type Found = BTreeMap<(String, String), Offender>;

fn note(found: &mut Found, ship: &str, place: String, offender: Offender) {
    let key = (ship.to_owned(), place);
    match found.get(&key) {
        Some(was) if was.headroom <= offender.headroom => {}
        _ => {
            found.insert(key, offender);
        }
    }
}

fn ships() -> Vec<String> {
    let dir = common::data_root().join("ships");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| {
            let path = e.ok()?.path();
            (path.extension()? == "json").then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .collect();
    names.sort();
    names
}

/// Samples from a low to a high, `step` apart at the most, ends included.
fn samples(low: f64, high: f64, step: f64) -> Vec<f64> {
    if high <= low {
        return vec![(low + high) * 0.5];
    }
    let n = SimMath::max(((high - low) / step).ceil(), 1.0) as usize;
    (0..=n)
        .map(|i| low + (high - low) * i as f64 / n as f64)
        .collect()
}

fn scan_ramps(ship: &str, room: &EyeRoom, rules: &BrawlRules, found: &mut Found) {
    let layout = room.layout();
    let surfaces = deck::surfaces(layout);
    for (index, ramp) in layout.ramps.iter().enumerate() {
        let a = ramp.area.position;
        let b = ramp.area.end();
        let (run, across) = match ramp.axis {
            RampAxis::X => ((a.x, b.x), (a.y, b.y)),
            RampAxis::Z => ((a.y, b.y), (a.x, b.x)),
        };
        for along in samples(run.0, run.1, ALONG) {
            for side in samples(across.0 + INSET, across.1 - INSET, ACROSS) {
                let (x, z) = match ramp.axis {
                    RampAxis::X => (along, side),
                    RampAxis::Z => (side, along),
                };
                let feet = Vec3::new(x, ramp.height_at(x, z), z);
                let Some((headroom, over)) = eye_short(room, &surfaces, rules, feet) else {
                    continue;
                };
                {
                    note(
                        found,
                        ship,
                        format!("ramp {index}"),
                        Offender {
                            headroom,
                            over,
                            at: format!(
                                "{:.2} m along its {:.2} m run (feet ({x:.2}, {:.2}, {z:.2}))",
                                along - run.0,
                                run.1 - run.0,
                                feet.y
                            ),
                        },
                    );
                }
            }
        }
    }
}

/// The lowest a solid is drawn over a footprint, and where the sim has its underside (what
/// holds a body back or over it): a deck at its height, a stair a wedge down to its base, a
/// blocker its bottom; and its top.
fn reaches(layout: &ShipLayout, solid: Solid) -> (f64, f64, f64) {
    match solid {
        Solid::Platform(i) => {
            let p = &layout.platforms[i];
            (p.height - layout.deck_thickness, p.height, p.height)
        }
        Solid::Ramp(i) => {
            let r = &layout.ramps[i];
            (
                r.base() - STAIR_DEPTH,
                r.base(),
                SimMath::max(r.start_height, r.end_height),
            )
        }
        Solid::Blocker(i) => {
            let b = &layout.blockers[i];
            (b.bottom, b.bottom, b.top)
        }
    }
}

/// How high a solid's top is at a point.
fn top_at(layout: &ShipLayout, solid: Solid, x: f64, z: f64) -> f64 {
    match solid {
        Solid::Ramp(i) => layout.ramps[i].height_at(x, z),
        _ => reaches(layout, solid).2,
    }
}

/// How far a point in the ship's plane is from a solid's footprint (0 within it).
fn distance_to(layout: &ShipLayout, solid: Solid, x: f64, z: f64) -> f64 {
    if let Solid::Blocker(i) = solid {
        let b = &layout.blockers[i];
        if b.shape == BlockerShape::Cylinder {
            return SimMath::max(sim::Vec2::new(x, z).distance_to(b.centre) - b.radius, 0.0);
        }
    }
    let area = footprint(layout, solid);
    let end = area.end();
    let dx = SimMath::max(SimMath::max(area.position.x - x, x - end.x), 0.0);
    let dz = SimMath::max(SimMath::max(area.position.y - z, z - end.y), 0.0);
    (dx * dx + dz * dz).sqrt()
}

/// Whether a body stands upright with its feet at a point: the sim leaves it room over them to
/// stand (not crawl), and nothing that holds it back — a deck's edge, a stair or a blocker
/// higher there than it steps onto and lower than its head — stands within its radius.
fn a_body_stands(room: &EyeRoom, surfaces: &Surfaces, rules: &BrawlRules, feet: Vec3) -> bool {
    if rules.headroom(surfaces, feet) < rules.body_height {
        return false;
    }
    let layout = room.layout();
    for &solid in room.near(feet.x, feet.z) {
        if distance_to(layout, solid, feet.x, feet.z) >= rules.body_radius {
            continue;
        }
        let (_, sim_under, _) = reaches(layout, solid);
        let top = top_at(layout, solid, feet.x, feet.z);
        if top > feet.y + rules.step_height && sim_under < feet.y + rules.body_height {
            return false;
        }
    }
    true
}

/// Where a body stands upright with its feet at a point and its eye has too little room: the
/// lowest headroom over the feet, or the eye `EYE_HEIGHT` over them within `NEAR` of a solid
/// beside it; how much room it has and under what. `None` where the eye is clear, or no body
/// stands there.
fn eye_short(
    room: &EyeRoom,
    surfaces: &Surfaces,
    rules: &BrawlRules,
    feet: Vec3,
) -> Option<(f64, String)> {
    let layout = room.layout();
    let mut short: Option<(f64, String)> = None;
    if let Some(Overhead { solid, headroom }) = room.headroom(feet, rules.step_height) {
        if headroom < NEEDED {
            short = Some((headroom, solid.name(layout)));
        }
    }
    let eye = Vec3::new(feet.x, feet.y + EYE_HEIGHT, feet.z);
    if let Some(clip) = room.clipped(eye) {
        let headroom = EYE_HEIGHT - clip.over_underside;
        if short.as_ref().is_none_or(|(h, _)| headroom < *h) {
            short = Some((
                headroom,
                format!("{} (beside the eye)", clip.solid.name(layout)),
            ));
        }
    }
    short.filter(|_| a_body_stands(room, surfaces, rules, feet))
}

fn scan_decks(ship: &str, room: &EyeRoom, rules: &BrawlRules, found: &mut Found) {
    let layout = room.layout();
    let surfaces = deck::surfaces(layout);
    let all: Vec<Solid> = solids(layout).collect();
    for (index, deck) in layout.platforms.iter().enumerate() {
        for &solid in &all {
            if solid == Solid::Platform(index) {
                continue;
            }
            let (drawn_low, sim_under, _) = reaches(layout, solid);
            let gap = drawn_low - deck.height;
            // Over it, nearer than the eye needs, and with room for a body by the sim's rules.
            if sim_under - deck.height < rules.body_height
                || gap >= NEEDED
                || gap <= rules.step_height && !matches!(solid, Solid::Ramp(_))
            {
                continue;
            }
            let over = footprint(layout, solid);
            if !over.intersects(deck.area, false) {
                continue;
            }
            let (a, b) = (over.end(), deck.area.end());
            let lo = sim::Vec2::new(
                SimMath::max(over.position.x, deck.area.position.x),
                SimMath::max(over.position.y, deck.area.position.y),
            );
            let hi = sim::Vec2::new(SimMath::min(a.x, b.x), SimMath::min(a.y, b.y));
            for x in samples(lo.x + INSET, hi.x - INSET, DECK_STEP) {
                for z in samples(lo.y + INSET, hi.y - INSET, DECK_STEP) {
                    let feet = Vec3::new(x, deck.height, z);
                    if surfaces.landing(feet, Surfaces::NONE) != index as i32 {
                        continue;
                    }
                    let Some((headroom, over)) = eye_short(room, &surfaces, rules, feet) else {
                        continue;
                    };
                    note(
                        found,
                        ship,
                        format!("platform {index}"),
                        Offender {
                            headroom,
                            over,
                            at: format!("feet ({x:.2}, {:.2}, {z:.2})", feet.y),
                        },
                    );
                }
            }
        }
    }
}

fn scan() -> Found {
    let rules = deck::rules();
    let mut found = Found::new();
    for ship in ships() {
        let room = EyeRoom::new(Arc::new(deck::layout(&ship)));
        scan_ramps(&ship, &room, &rules, &mut found);
        scan_decks(&ship, &room, &rules, &mut found);
    }
    found
}

/// The list as the scan finds it, in the known list's own words.
fn listed(found: &Found) -> String {
    let mut text = String::from(
        "# Places where the eye has too little headroom (tests/eye_headroom.rs, ADR 0054):\n\
         # ship, place, worst headroom in metres (needed: eye height + near plane), and a note.\n\
         # Only ever shrinks: fix the data, then take the line out.\n",
    );
    for ((ship, place), o) in found {
        let _ = writeln!(
            text,
            "{ship} {place} {:.3}  # under {}, at {}",
            o.headroom, o.over, o.at
        );
    }
    text
}

fn known() -> BTreeMap<(String, String), f64> {
    let path = common::manifest_dir().join("tests/eye_headroom_known.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut known = BTreeMap::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let [ship, kind, index, headroom] = words[..] else {
            panic!("eye_headroom_known.txt: `{line}` is not `ship kind index headroom`");
        };
        let headroom: f64 = headroom
            .parse()
            .unwrap_or_else(|_| panic!("eye_headroom_known.txt: `{line}`: a headroom"));
        known.insert((ship.to_owned(), format!("{kind} {index}")), headroom);
    }
    known
}

/// How much worse than listed a place may be found: the list's rounding.
const LISTED_TO: f64 = 0.0005;

#[test]
fn the_eye_has_its_headroom_everywhere_but_where_listed() {
    let found = scan();
    let known = known();
    let mut wrong = Vec::new();
    for ((ship, place), o) in &found {
        let say = format!(
            "{ship} {place}: the eye has {:.3} m under {} at {} (it needs {NEEDED:.2})",
            o.headroom, o.over, o.at
        );
        match known.get(&(ship.clone(), place.clone())) {
            None => wrong.push(format!("new: {say}")),
            Some(&listed) if o.headroom < listed - LISTED_TO => {
                wrong.push(format!("worse than the {listed:.3} listed: {say}"))
            }
            Some(_) => {}
        }
    }
    for ((ship, place), listed) in &known {
        if !found.contains_key(&(ship.clone(), place.clone())) {
            wrong.push(format!(
                "{ship} {place} (listed at {listed:.3}) has its headroom now: take it off the list"
            ));
        }
    }
    if !wrong.is_empty() {
        let out = common::manifest_dir().join("../../target/eye_headroom_found.txt");
        let _ = std::fs::write(&out, listed(&found));
        panic!(
            "{} place(s) differ from tests/eye_headroom_known.txt (the list as found: {}):\n{}",
            wrong.len(),
            out.display(),
            wrong.join("\n")
        );
    }
}

/// The owner's replay went through the steamer's cabin floor on this stair: the list holds it.
#[test]
fn the_steamer_cabin_stair_is_known() {
    let found = scan();
    let o = &found[&("steamer".to_owned(), "ramp 20".to_owned())];
    assert!(o.headroom < NEEDED, "{o:?}");
    assert!(o.over.starts_with("platform 46"), "{o:?}");
}
