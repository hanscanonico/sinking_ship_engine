//! TitanicStaticTests (from the Godot tests/unit/core/test_titanic_static.gd, test for test).
//! The Titanic's flooding, standing still (SH34): her compartments opened to the sea, each
//! flooded cell's water up to the sea's plane at whatever attitude she settles at, and she
//! floated on them until her lift and her weight agree. The assertions are the 1912 inquiry's
//! evidence and the research's numbers (§SH34), each at the draught its source took — the
//! night's, as her data floats her, or the design's load waterline Wilding's flooding plans were
//! drawn at; her watertight compartment is every cell between two of her bulkheads under their
//! tops, her double bottom left intact. Her sisters are read as their structures alone.

use crate::common::{flooding, sinking as data};
use sim::sinking::hydrostatics::Sea;
use sim::sinking::ship_wall::WallAxis;
use sim::sinking::{FloodCell, HitMapper, Hydrostatics, SeaPhysics, ShipStructure, ShipWall};
use sim::{ExactMath, SimMath, SimText};
use std::sync::Arc;

/// Her compartments from her bow, as her bulkheads A–P part her (BOT).
const COMPARTMENTS: [&str; 16] = [
    "forepeak",
    "hold_1",
    "hold_2",
    "hold_3",
    "boiler_room_6",
    "boiler_room_5",
    "boiler_room_4",
    "boiler_room_3",
    "boiler_room_2",
    "boiler_room_1",
    "engine_room",
    "turbine_room",
    "electric_room",
    "after_hold_fwd",
    "after_hold_aft",
    "after_peak",
];

const LONG_TON: f64 = 1016.0469;

/// Her displacement at her load waterline, 34 ft 7 in: the inquiry's 52 310 tons.
const LOAD: f64 = 52310.0 * LONG_TON;

/// How near two settlings must come for her to have come to rest, in metres and slopes.
const SETTLED: f64 = 1e-4;
const STEPS: i32 = 80;

/// The research's: two adjacent compartments leave half a metre to her bulkhead deck; 0.19° of
/// trim for each 1 000 long tons she takes in forward, ± 30 %, about a point 176–182 m from her
/// bow (#395) — read with the night's six damaged compartments open.
const SPARE: f64 = 0.5;
const TRIM_PER_THOUSAND: f64 = 0.19;
const TRIM_SHARE: f64 = 0.3;
const PIVOT_LEAST: f64 = 176.0;
const PIVOT_MOST: f64 = 182.0;

/// Her bow, where her stem meets her waterline: her forward perpendicular, read off The
/// Shipbuilder's Plate III as her generator does (tools/gen_titanic.py, X_FP).
const BOW: f64 = 129.5;

/// How she floats with some compartments open to the sea.
struct Floated {
    sea: Option<Sea>,
    /// The sea she took in, in m³.
    water: f64,
    /// Whether she came to rest at all.
    rests: bool,
    /// The least height of a bulkhead's top over the sea: every one of hers, and those at the
    /// ends of what is flooded.
    spare: f64,
    spare_ends: f64,
}

/// The Titanic, her bulkheads from her bow, and the sea she displaces herself.
struct Titanic {
    structure: Arc<ShipStructure>,
    sea: SeaPhysics,
    walls: Vec<ShipWall>,
    /// The sea she displaces herself, in m³: the night's, or her load's.
    own: f64,
}

fn titanic() -> Titanic {
    let structure = Arc::new(flooding::structure("titanic"));
    let sea = data::sea();
    let mut walls: Vec<ShipWall> = structure
        .walls
        .iter()
        .filter(|wall| {
            // She has fifteen bulkheads: a stepped one's stretch off its line (B's, M's,
            // *_step) is a second piece of it, no sixteenth.
            let piece = wall.name.ends_with("_step") || wall.name.ends_with("_face");
            wall.axis == WallAxis::Across && !piece
        })
        .cloned()
        .collect();

    // From her bow: no two of her bulkheads stand at one x, so the order is total.
    walls.sort_by(|a, b| b.at.total_cmp(&a.at));
    assert_eq!(
        walls.len(),
        COMPARTMENTS.len() - 1,
        "fifteen bulkheads part her into sixteen"
    );
    let own = structure.total_mass() / sea.sea_density;
    Titanic {
        structure,
        sea,
        walls,
        own,
    }
}

impl Titanic {
    /// Loads her to her load waterline: what she carries more than the night, over her centre of
    /// mass, so she stays level.
    fn at_load(&mut self) {
        self.own = LOAD / self.sea.sea_density;
    }

    /// From her bow, a compartment runs from bulkhead index to bulkhead index - 1: its x from
    /// aft to fore.
    fn span(&self, index: usize) -> [f64; 2] {
        let aft = if index == self.walls.len() {
            f64::NEG_INFINITY
        } else {
            self.walls[index].at
        };
        let fore = if index == 0 {
            f64::INFINITY
        } else {
            self.walls[index - 1].at
        };
        [aft, fore]
    }

    /// The cells of some compartments, by index from her bow: every cell between its bulkheads
    /// under the lower of their tops, her double bottom kept.
    fn cells_of(&self, flooded: &[usize]) -> Vec<FloodCell> {
        let mut found = Vec::new();
        for &index in flooded {
            let span = self.span(index);
            let mut top = f64::INFINITY;
            for wall in [index as i32 - 1, index as i32] {
                if wall >= 0 && (wall as usize) < self.walls.len() {
                    top = SimMath::min(top, self.walls[wall as usize].top);
                }
            }

            for cell in &self.structure.cells {
                let middle = (cell.low.x + cell.high.x) * 0.5;
                if middle <= span[0] || middle >= span[1] || cell.low.y >= top {
                    continue;
                }

                if cell.name.starts_with("db_") {
                    continue;
                }

                found.push(cell.clone());
            }
        }

        found
    }

    /// Her rest with some compartments open to the sea: their cells filled to its plane, her
    /// lift found again, until the two agree.
    fn float(&self, flooded: &[usize], given: Option<Vec<FloodCell>>) -> Floated {
        let mut made = Floated {
            sea: None,
            water: 0.0,
            rests: false,
            spare: f64::INFINITY,
            spare_ends: f64::INFINITY,
        };
        let cells = match given {
            Some(given) if !given.is_empty() => given,
            _ => self.cells_of(flooded),
        };
        let own = self.own;
        let centre = self.structure.mass_centre();
        let sections = &self.structure.sections;
        let whole = Hydrostatics::cut_hull(sections, &Hydrostatics::level(f64::INFINITY)).volume;
        let mut sea = Hydrostatics::rest(sections, own, &centre);
        for _ in 0..STEPS {
            let mut water = 0.0;
            let mut moment = [own * centre[0], own * centre[1], own * centre[2]];
            for cell in &cells {
                let cut = Hydrostatics::cut_box(
                    cell.low.x,
                    cell.high.x,
                    cell.low.y,
                    cell.high.y,
                    cell.low.z,
                    cell.high.z,
                    &sea,
                );
                let held = cut.volume * cell.shape * cell.permeability_in(&self.sea);
                water += held;
                moment[0] += held * cut.x;
                moment[1] += held * cut.y;
                moment[2] += held * cut.z;
            }

            let total = own + water;
            if total >= whole {
                return made;
            }

            let weight = [moment[0] / total, moment[1] / total, moment[2] / total];
            let next = Hydrostatics::rest(sections, total, &weight);
            let settled = (next.height - sea.height).abs() < SETTLED
                && (next.trim() - sea.trim()).abs() < SETTLED;
            sea = next;
            made.water = water;
            if settled {
                made.rests = true;
                break;
            }
        }

        for (index, wall) in self.walls.iter().enumerate() {
            let over = -sea.depth(wall.at, wall.top, 0.0);
            made.spare = SimMath::min(made.spare, over);
            let aft_flooded = flooded.contains(&(index + 1));
            let fore_flooded = flooded.contains(&index);
            if aft_flooded != fore_flooded {
                made.spare_ends = SimMath::min(made.spare_ends, over);
            }
        }

        made.sea = Some(sea);
        made
    }

    /// Whether she floats with some compartments open: at rest, and the sea under the top of
    /// every bulkhead closing what is flooded, so none spills into the next.
    fn floats(&self, flooded: &[usize]) -> bool {
        let made = self.float(flooded, None);
        made.rests && made.spare_ends > 0.0
    }
}

fn named(flooded: &[usize]) -> String {
    flooded
        .iter()
        .map(|&index| COMPARTMENTS[index])
        .collect::<Vec<_>>()
        .join(" + ")
}

fn trim_deg(made: &Floated) -> f64 {
    match &made.sea {
        Some(sea) => ExactMath::atan(sea.trim()) * 180.0 / SimMath::PI,
        None => f64::NAN,
    }
}

#[test]
fn any_two_adjacent_compartments_float_with_half_a_metre_to_spare() {
    // BOT: "so placed that the ship would remain afloat in the event of any two adjoining
    // compartments being flooded"; Wilding, on his plan at her load waterline: "The lowest case
    // ... was 2 feet 7 inches".
    let mut titanic = titanic();
    titanic.at_load();
    for first in 0..COMPARTMENTS.len() - 1 {
        let pair = [first, first + 1];
        let made = titanic.float(&pair, None);
        println!(
            "{}: spare {} m, trim {}°",
            named(&pair),
            SimText::fixed(made.spare, 2),
            SimText::fixed(trim_deg(&made), 2)
        );
        assert!(made.rests, "{}: she comes to rest", named(&pair));
        assert!(
            made.spare >= SPARE,
            "{}: half a metre to her bulkhead deck: {}",
            named(&pair),
            made.spare
        );
    }
}

#[test]
fn the_first_four_float_and_the_first_five_founder() {
    // BOT: "the ship, even with these four compartments flooded would have remained afloat. But
    // she could not remain afloat with the four forward compartments and the forward boiler room
    // (No. 6) also flooded."
    let titanic = titanic();
    let four = [0, 1, 2, 3];
    let five = [0, 1, 2, 3, 4];
    let floated = titanic.float(&four, None);
    println!(
        "the first four: spare at bulkhead D {} m, trim {}°",
        SimText::fixed(floated.spare_ends, 2),
        SimText::fixed(trim_deg(&floated), 2)
    );
    assert!(titanic.floats(&four), "the first four float");
    let foundered = titanic.float(&five, None);
    println!(
        "the first five: spare at bulkhead E {} m",
        SimText::fixed(foundered.spare_ends, 2)
    );
    assert!(!titanic.floats(&five), "the first five founder");
}

#[test]
fn any_three_of_the_first_four_float() {
    // Wilding, 20364: "the ship would have floated at the time of the accident if any three of
    // these forward compartments had been flooded".
    let titanic = titanic();
    for left_out in 0..4 {
        let three: Vec<usize> = (0..4).filter(|&index| index != left_out).collect();
        assert!(titanic.floats(&three), "{} float", named(&three));
    }
}

#[test]
fn the_three_compartment_exceptions_founder() {
    // She was built for two (BOT); at her design's load waterline some three adjacent
    // compartments sink her. The inquiry names none but the forward four, which float at the
    // night's waterline (above); the exception asserted is the one its evidence brackets — No. 3
    // hold with boiler rooms 6 and 5, the two whose flooding "sealed the doom of the ship" (BOT)
    // — and the rest are printed: the model's, not a source's.
    let mut titanic = titanic();
    titanic.at_load();
    let mut foundering = Vec::new();
    for first in 0..COMPARTMENTS.len() - 2 {
        let three = [first, first + 1, first + 2];
        if !titanic.floats(&three) {
            foundering.push(named(&three));
        }
    }

    println!(
        "at load, three adjacent compartments that founder: {}",
        foundering.join(", ")
    );
    assert!(
        foundering
            .iter()
            .any(|three| three == "hold_3 + boiler_room_6 + boiler_room_5"),
        "No. 3 hold and boiler rooms 6 and 5: {foundering:?}"
    );
}

#[test]
fn trim_per_thousand_tons_forward_about_her_pivot() {
    // The research's: 0.19° a 1 000 long tons taken in forward, pivoting 176–182 m from her bow
    // (#395) — read with the six compartments the night opened flooded to the sea (BOT: "the
    // forepeak, No. 1 hold, No. 2 hold, No. 3 hold, No. 6 boiler room, No. 5 boiler room").
    let titanic = titanic();
    let intact = titanic.float(&[], None);
    let floated = titanic.float(&[0, 1, 2, 3, 4, 5], None);
    let tons = floated.water * titanic.sea.sea_density / LONG_TON;
    let trim = trim_deg(&floated);
    let per_thousand = trim / tons * 1000.0;

    // Where her draught is the same as intact: the two seas' depths meet.
    let keel = titanic.structure.keel_y;
    let flooded_sea = floated.sea.as_ref().expect("she rests flooded");
    let intact_sea = intact.sea.as_ref().expect("she rests intact");
    let a = flooded_sea.depth(0.0, keel, 0.0) - intact_sea.depth(0.0, keel, 0.0);
    let b = flooded_sea.depth(1.0, keel, 0.0) - intact_sea.depth(1.0, keel, 0.0);
    let pivot_x = -a / (b - a);
    println!(
        "the night's six: {} long tons in, trim {}° — {}° a 1 000 tons; pivot x {} m, {} m from \
         her bow",
        SimText::fixed(tons, 0),
        SimText::fixed(trim, 2),
        SimText::fixed(per_thousand, 3),
        SimText::fixed(pivot_x, 1),
        SimText::fixed(BOW - pivot_x, 1)
    );
    assert!(
        (per_thousand - TRIM_PER_THOUSAND).abs() <= TRIM_PER_THOUSAND * TRIM_SHARE,
        "0.19° a 1 000 tons: {per_thousand}"
    );
    assert!(
        (PIVOT_LEAST..=PIVOT_MOST).contains(&(BOW - pivot_x)),
        "pivoting 176–182 m from her bow: {}",
        BOW - pivot_x
    );
}

#[test]
fn the_nights_damage_is_the_inquirys() {
    // BOT: damage "at about 10 feet above the level of the keel", from the forepeak to No. 5
    // boiler room "at 2 feet from the watertight bulkhead between Nos. 5 and 6"; Wilding, 20422:
    // the holes' aggregate area "somewhere about 12 square feet". Its total area — every hole the
    // bake opens, the firemen's passage's with her shell's — is the calibration value (R32): as a
    // discharge area (× 0.6) in the research's 0.5–1.1 m², at its foot so that she lasts the
    // night as long as her data lets her (TitanicNightTests); about 9 square feet, the foot of
    // the 9–15 that test holds her to.
    let titanic = titanic();
    let structure = &titanic.structure;
    let hit = data::hit("titanic_night");
    let bulkhead_e = &titanic.walls[4];
    assert_eq!(hit.side, 1, "her starboard side");
    assert!(
        (hit.start_x - (bulkhead_e.at - (2.0 * 0.3048))).abs() <= 0.01,
        "2 ft abaft bulkhead E: {}",
        hit.start_x
    );
    assert!(hit.end_x() > titanic.walls[0].at, "into her forepeak");
    let over_keel = structure.waterline_y - hit.depth_start - structure.keel_y;
    assert!(
        (over_keel - (10.0 * 0.3048)).abs() <= 0.1,
        "about 10 ft over her keel: {over_keel}"
    );
    let scenario = data::scenario("titanic_open_sea");
    let area = HitMapper::map_explicit(
        &Arc::new(hit),
        structure,
        scenario.hit.as_ref().expect("her bands"),
    )
    .area();
    println!(
        "the night's holes: {} m², {} ft²",
        SimText::fixed(area, 3),
        SimText::fixed(area / (0.3048 * 0.3048), 1)
    );
    assert!(
        (area - (9.0 * 0.3048 * 0.3048)).abs() <= 0.01,
        "about 9 square feet: {area}"
    );
    let discharge = area * titanic.sea.discharge;
    assert!(
        (0.5..=1.1).contains(&discharge),
        "a discharge area in the research's band: {discharge}"
    );
}

#[test]
fn the_inquirys_counterfactual_bulkhead_to_c_deck_floats_her() {
    // BOT, "Watertight subdivision": "with the bulkhead abaft No. 5 boiler room carried to C
    // deck the ship would have remained afloat if the compartments certainly known to have been
    // damaged had been flooded" (Scarrott, 518) — the night's six, at the night's draught.
    // Bulkhead F raised to C deck, the six are one space under it: every cell between her bow
    // and F under C deck, her double bottom kept. Without it (above) the first five already
    // founder.
    let titanic = titanic();
    let bulkhead_f = &titanic.walls[5];
    let cells: Vec<FloodCell> = titanic
        .structure
        .cells
        .iter()
        .filter(|cell| {
            let middle = (cell.low.x + cell.high.x) * 0.5;
            middle > bulkhead_f.at && cell.low.y < 0.0 && !cell.name.starts_with("db_")
        })
        .cloned()
        .collect();
    let made = titanic.float(&[0, 1, 2, 3, 4, 5], Some(cells));
    let spare = match &made.sea {
        Some(sea) => -sea.depth(bulkhead_f.at, 0.0, 0.0),
        None => f64::NEG_INFINITY,
    };
    println!(
        "the night's six under C deck: C deck at F {} m over the sea",
        SimText::fixed(spare, 2)
    );
    assert!(made.rests, "she comes to rest");
    assert!(
        spare > 0.0,
        "the sea stays under C deck at bulkhead F: {spare}"
    );
}

#[test]
fn her_sisters_carry_their_bulkheads() {
    // The Shipbuilder, 1914: Britannic's "sixteen transverse bulkheads, five of which extend to
    // a height of over 40 feet above the deepest load-line", and "a complete inner skin" along
    // her boiler and engine rooms; the Olympic altered "by the introduction of an inner skin".
    // Test-only hulls, played by name as her variants, never in the fleet.
    for sister in ["titanic_olympic_1913", "titanic_britannic"] {
        let structure = flooding::fixture_structure(sister);
        assert!(
            structure.problems().is_empty(),
            "{sister}'s structure loads: {:?}",
            structure.problems()
        );
        let mut bulkheads = 0;
        let mut raised = 0;
        let mut skin = 0;
        for wall in &structure.walls {
            if wall.axis == WallAxis::Along {
                skin += 1;
                continue;
            }

            // (A stepped bulkhead's second piece, *_step, and a tunnel's after face, *_face, are
            // no bulkheads of their own.)
            if wall.name.ends_with("_step") || wall.name.ends_with("_face") {
                continue;
            }

            bulkheads += 1;
            if wall.top > 0.0 {
                raised += 1;
            }
        }

        let expected = if sister == "titanic_britannic" {
            16
        } else {
            15
        };
        assert_eq!(bulkheads, expected, "{sister}'s bulkheads");
        assert_eq!(raised, 5, "{sister}: five carried over C deck");
        assert!(skin > 0, "{sister}: an inner skin");
        assert!(
            !data::fleet().names().iter().any(|name| name == sister),
            "the fleet never lists {sister}"
        );
    }
}
