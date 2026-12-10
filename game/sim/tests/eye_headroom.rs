//! The eye clear of her solids wherever a seat stands or crawls on every ship's stairs and
//! decks, ducked as the view ducks it (ADR 0054, 0079). A ratchet: `eye_headroom_known.txt`
//! may only shrink; a failure writes the list as it is now to `target/eye_headroom_found.txt`.

use crate::common;

use common::deck;
use sim::eye_clearance::{
    footprint, settled, solids, EyeRoom, Solid, CRAWL_EYE, DUCK_CLEAR, DUCK_FULL, DUCK_REACH,
    EYE_HEIGHT, NEAR, NEEDED, STAIR_DEPTH, STOOP,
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

/// A place where the eye is in her solids even ducked: its worst point.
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

/// Whether a body is on its feet at a point, upright or crawling: the sim leaves it room over
/// them, and nothing that holds it back — a deck's edge, a stair or a blocker higher there than
/// it steps onto and lower than its head — stands within its radius.
fn a_body_is(room: &EyeRoom, surfaces: &Surfaces, rules: &BrawlRules, feet: Vec3) -> bool {
    let headroom = rules.headroom(surfaces, feet);
    if headroom < rules.crawl_height {
        return false;
    }
    let tall = if headroom < rules.body_height {
        rules.crawl_height
    } else {
        rules.body_height
    };
    let layout = room.layout();
    for &solid in room.near(feet.x, feet.z) {
        if distance_to(layout, solid, feet.x, feet.z) >= rules.body_radius {
            continue;
        }
        let (_, sim_under, _) = reaches(layout, solid);
        let top = top_at(layout, solid, feet.x, feet.z);
        if top > feet.y + rules.step_height && sim_under < feet.y + tall {
            return false;
        }
    }
    true
}

/// Where a body on its feet at a point has its eye in her solids, as high as the view may put
/// it (`EyeRoom::eye_height`): the room under what clips it, and what that is. `None` where
/// the eye is clear or no body is.
fn eye_short(
    room: &EyeRoom,
    surfaces: &Surfaces,
    rules: &BrawlRules,
    feet: Vec3,
) -> Option<(f64, String)> {
    let layout = room.layout();
    let height = room.eye_height(feet, rules.step_height);
    let eye = Vec3::new(feet.x, feet.y + height, feet.z);
    let clip = room.clipped(eye)?;
    let how = if height < EYE_HEIGHT {
        format!("the eye ducked to {height:.2}")
    } else {
        "beside the eye".to_owned()
    };
    let short = (
        height - clip.over_underside,
        format!("{} ({how})", clip.solid.name(layout)),
    );
    a_body_is(room, surfaces, rules, feet).then_some(short)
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
            // Over it, nearer than the eye stands under, and with room for a body to stand or
            // crawl by the sim's rules.
            if sim_under - deck.height < rules.crawl_height
                || gap >= NEEDED + DUCK_CLEAR
                || gap <= rules.step_height && !matches!(solid, Solid::Ramp(_))
            {
                continue;
            }
            // As far round it as an eye ducks for it.
            let over = footprint(layout, solid).grow(DUCK_REACH);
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
        "# Places where the eye is in her solids even ducked (tests/eye_headroom.rs, ADR 0054, 0079):\n\
         # ship, place, the least room over the feet under what clips it, in metres, and a note.\n\
         # Only ever shrinks: fix the data or the view, then take the line out.\n",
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
            "{ship} {place}: the eye has {:.3} m under {} at {}",
            o.headroom, o.over, o.at
        );
        match known.get(&(ship.clone(), place.clone())) {
            None => wrong.push(format!("new: {say}")),
            Some(&listed) if o.headroom < listed - LISTED_TO => {
                wrong.push(format!("worse than the {listed:.3} listed: {say}"));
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

/// The owner's replay went through the steamer's cabin floor on this stair (ADR 0054): standing
/// upright the eye is in the floor's slab, ducked it is under it.
#[test]
fn on_the_steamer_cabin_stair_the_eye_ducks_under_the_cabin_floor() {
    let rules = deck::rules();
    let room = EyeRoom::new(Arc::new(deck::layout("steamer")));
    let ramp = &room.layout().ramps[20];
    let (x, z) = (-5.10, -1.88);
    let feet = Vec3::new(x, ramp.height_at(x, z), z);
    let upright = room
        .clipped(Vec3::new(x, feet.y + EYE_HEIGHT, z))
        .expect("upright, in the cabin floor");
    assert_eq!(upright.solid, Solid::Platform(46));
    let height = room.eye_height(feet, rules.step_height);
    assert!(height < EYE_HEIGHT && height > EYE_HEIGHT - 0.2, "{height}");
    assert!(room.clipped(Vec3::new(x, feet.y + height, z)).is_none());
}

/// In the steamer's double bottom, where the sim makes a body crawl under the stokehold's
/// floor, the eye follows it down: under the floor as it may stand, and a crawler's.
#[test]
fn in_the_steamer_double_bottom_the_eye_follows_the_crawler_down() {
    let rules = deck::rules();
    let room = EyeRoom::new(Arc::new(deck::layout("steamer")));
    let surfaces = deck::surfaces(room.layout());
    let feet = Vec3::new(1.37, -5.31, -2.63);
    assert_eq!(rules.height_at(&surfaces, feet), rules.crawl_height);
    assert!(a_body_is(&room, &surfaces, &rules, feet));
    let may = room.eye_height(feet, rules.step_height);
    assert!((CRAWL_EYE..0.7).contains(&may), "{may}");
    for height in [may, settled(may, true)] {
        let eye = Vec3::new(feet.x, feet.y + height, feet.z);
        assert!(room.clipped(eye).is_none(), "{height}");
    }
    assert_eq!(settled(may, true), CRAWL_EYE);
}

/// What the duck's distances take of her rules and her ships: a body a solid holds back
/// stands farther from it than an eye ducks for it, a standing body's eye never ducks under
/// `STOOP`, and the lowest space a body crawls into leaves a crawler's eye clear.
#[test]
fn the_ducks_distances_fit_her_rules() {
    let rules = deck::rules();
    assert!(DUCK_REACH < rules.body_radius);
    let walk = rules.walk_speed * sim::ticks::Ticks::SECONDS_PER_TICK;
    assert!(DUCK_FULL >= NEAR + walk, "{walk}");
    for ship in ships() {
        let thick = deck::layout(&ship).deck_thickness;
        let under = SimMath::max(thick, STAIR_DEPTH) + NEAR + DUCK_CLEAR;
        assert!(STOOP <= rules.body_height - under, "{ship}");
        assert!(CRAWL_EYE <= rules.crawl_height - thick - NEAR, "{ship}");
    }
}
