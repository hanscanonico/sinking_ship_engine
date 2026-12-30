//! A wall's outside face under a cell's eaves must not go indoors, black with the sun behind it.

use crate::common;
use drawing::her_measures::{self, BLOCKER_SHORT, GEAR_HEIGHT};
use drawing::{inside, sorting};

use drawing::deck_furniture::{self, Piece};
use drawing::hull_shape::HullShape;
use drawing::mesh_builder::PROBE;
use drawing::room_space::RoomSpace;
use drawing::{axes, cover, eaves};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

/// Metres between the points a wall is tried at.
const SPACING: f64 = 0.5;
const PROBE_F: f64 = PROBE as f64;

#[test]
fn the_aft_wall_of_her_second_class_house_looks_at_the_open_air() {
    let layout = common::ship("titanic");
    let indoors = sorting::indoors(&layout).unwrap();

    // The house's aft wall stands at x -74.875 under a roof, and a cell, out to -74.975.
    assert!(
        !indoors(axes::point_of(-74.875 - PROBE_F, 9.5, 0.0)),
        "before its aft wall"
    );
    assert!(
        !indoors(axes::point_of(-74.95, 10.75, 0.0)),
        "under its eaves"
    );
    assert!(
        indoors(axes::point_of(-73.875 + PROBE_F, 9.5, 0.0)),
        "behind its aft wall, in the house"
    );
    assert!(indoors(axes::point_of(-70.0, 9.5, 0.0)), "in the house");
}

/// Her A deck's house stands most of a metre in from its cell's side.
#[test]
fn her_promenade_under_her_boat_deck_looks_at_the_open_air() {
    let indoors = sorting::indoors(&common::ship("titanic")).unwrap();
    for x in [-10.0, -0.4, 2.5] {
        assert!(
            !indoors(axes::point_of(x, 6.9, 8.9125 + PROBE_F)),
            "her starboard promenade at x {x}"
        );
        assert!(
            !indoors(axes::point_of(x, 6.9, -9.5375 - PROBE_F)),
            "her port promenade at x {x}"
        );
    }
    assert!(indoors(axes::point_of(-0.4, 6.9, 8.5)), "in the house");
}

/// Spray falls on her promenades, and none in her rooms.
#[test]
fn a_grain_is_told_indoors_as_all_else_is() {
    let layout = common::ship("titanic");
    let structure = layout.structure.as_ref().unwrap();
    let cells = CellMap::new(Arc::clone(structure));
    let indoors = inside::Indoors::of(&layout).unwrap();
    let held = |x: f64, y: f64, z: f64| indoors.holds_grain(Some(&cells), Vec3::new(x, y, z));
    assert!(held(-0.4, 6.9, 8.0), "in the house");
    assert!(held(-70.0, 9.5, 0.0), "in the second class house");
    assert!(!held(-10.0, 6.9, 9.6), "her starboard promenade");
    assert!(!held(9.0, 6.9, 6.5), "her promenade forward");
    assert!(!held(0.0, 40.0, 0.0), "over her");

    let (mut asked, mut unlike) = (0, 0);
    for cell in &structure.cells {
        let size = cell.high - cell.low;
        for share in 0..60 {
            let along = |k: f64| (f64::from(share) * k + 0.013) % 1.0;
            let at = cell.low + size * Vec3::new(along(0.618), along(0.382), along(0.755));
            asked += 1;
            let told = indoors.holds_grain(Some(&cells), at);
            unlike += i32::from(told != indoors.holds(Some(&cells), at));
        }
    }
    assert!(
        unlike * 50 < asked,
        "{unlike} of {asked} told unlike the rest"
    );
}

/// Forward of her lounge her house steps in five metres inside the cell; as the Godot game draws.
#[test]
fn what_no_room_holds_on_her_promenade_is_the_open_air() {
    let indoors = sorting::indoors(&common::ship("titanic")).unwrap();
    for x in [5.0, 9.0, 13.0] {
        assert!(
            !indoors(axes::point_of(x, 6.9, 4.725 + PROBE_F)),
            "her starboard promenade at x {x}"
        );
        assert!(
            indoors(axes::point_of(x, 6.9, 3.5)),
            "her A deck corridor at x {x}"
        );
        assert!(
            !indoors(axes::point_of(x, 5.5 + PROBE_F, 7.0)),
            "her promenade's deck at x {x}"
        );
        assert!(
            !indoors(axes::point_of(x, 8.375 - PROBE_F, 7.0)),
            "her promenade's deckhead at x {x}"
        );
        assert!(
            !indoors(axes::point_of(x, 5.5 + PROBE_F, 9.6)),
            "her promenade's deck by her cell's side at x {x}"
        );
    }
}

/// Forward of that a windowed wall along her side screens it, and no room holds it.
#[test]
fn her_screened_promenade_is_the_open_air() {
    let indoors = sorting::indoors(&common::ship("titanic")).unwrap();
    for x in [16.0, 20.0, 24.0] {
        assert!(
            !indoors(axes::point_of(x, 6.9, 4.725 + PROBE_F)),
            "her screened promenade at x {x}"
        );
        assert!(
            indoors(axes::point_of(x, 6.9, 3.5)),
            "her A deck corridor at x {x}"
        );
        assert!(
            !indoors(axes::point_of(x, 5.5 + PROBE_F, 9.0)),
            "her screened promenade's deck at x {x}"
        );
        assert!(
            !indoors(axes::point_of(x, 8.375 - PROBE_F, 9.0)),
            "her screened promenade's deckhead at x {x}"
        );
    }

    for x in [27.0, 31.0, 35.0] {
        assert!(
            !indoors(axes::point_of(x, 6.9, 8.663 + PROBE_F)),
            "the house's side on her screened promenade at x {x}"
        );
        assert!(
            indoors(axes::point_of(x, 6.9, 7.0)),
            "in the house at x {x}"
        );
    }
}

/// About half of what each is tried at, so a change that left the test asking little fails it.
fn least(name: &str) -> (usize, usize) {
    match name {
        "barque" => (40, 1500),
        "ferry" => (140, 3000),
        "freighter" => (450, 2700),
        "steamer" => (140, 2400),
        "titanic" => (1800, 160000),
        "trawler" => (80, 750),
        "tug" => (35, 700),
        other => panic!("no least for {other}"),
    }
}

const WORKERS: usize = 8;

#[derive(Default)]
struct Tried {
    outward: usize,
    inward: usize,
    wrong: Vec<String>,
}

#[test]
fn every_wall_looks_into_what_stands_before_it() {
    // The flat deck is a test ship of no structure.
    for name in common::FLEET.iter().filter(|name| **name != "flat_deck") {
        let name = *name;
        let started = Instant::now();
        let layout = common::ship(name);
        assert!(sorting::indoors(&layout).is_some(), "{name} has cells");
        let walls: Vec<&ShipBlocker> = layout
            .blockers
            .iter()
            .filter(|wall| {
                wall.shape == BlockerShape::Box && wall.top - wall.bottom >= GEAR_HEIGHT as f64
            })
            .collect();

        // Each worker with its own sorting and Outside; answers read back in the walls' order.
        let workers = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .clamp(1, WORKERS);
        let mut tried: Vec<Option<Tried>> = (0..walls.len()).map(|_| None).collect();
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|worker| {
                    let layout = &layout;
                    let walls = &walls;
                    scope.spawn(move || {
                        let indoors = sorting::indoors(layout).unwrap();
                        let outside = Outside::new(layout);
                        (worker..walls.len())
                            .step_by(workers)
                            .map(|index| (index, try_wall(walls[index], &outside, &*indoors)))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            for handle in handles {
                for (index, one) in handle.join().unwrap() {
                    tried[index] = Some(one);
                }
            }
        });

        let mut wrong = Vec::new();
        let (mut outward, mut inward, mut shown) = (0, 0, 0);
        for one in tried.into_iter().map(Option::unwrap) {
            outward += one.outward;
            inward += one.inward;
            for what in one.wrong {
                if shown < 20 {
                    wrong.push(format!("{name}: {what}"));
                }
                shown += 1;
            }
        }
        if shown > 20 {
            wrong.push(format!("{name}: {shown} in all"));
        }

        println!(
            "{name}: {outward} tried facing the open air, {inward} facing into her, in {:.1} s",
            started.elapsed().as_secs_f64()
        );
        let (least_out, least_in) = least(name);
        assert!(
            outward > least_out,
            "{name}: walls tried facing the open air"
        );
        assert!(inward > least_in, "{name}: walls tried facing into her");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

/// Open air within Eaves' REACH: drawn outdoors; one cell alone a metre before it: indoors.
fn try_wall(wall: &ShipBlocker, outside: &Outside, indoors: &dyn Fn(glam::Vec3) -> bool) -> Tried {
    let mut tried = Tried::default();
    let low = wall.area.position;
    let high = wall.area.end();
    let faces = [
        (
            Vec3::new(low.x, 0.0, low.y),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(-1.0, 0.0, 0.0),
            high.y - low.y,
        ),
        (
            Vec3::new(high.x, 0.0, low.y),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, 0.0),
            high.y - low.y,
        ),
        (
            Vec3::new(low.x, 0.0, low.y),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            high.x - low.x,
        ),
        (
            Vec3::new(low.x, 0.0, high.y),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            high.x - low.x,
        ),
    ];
    for (from, along, normal, length) in faces {
        let mut across = SPACING * 0.5;
        while across < length {
            let mut up = wall.bottom + (SPACING * 0.5);
            while up < wall.top - BLOCKER_SHORT as f64 {
                let on = from + (along * across) + Vec3::new(0.0, up, 0.0);
                let probe = on + (normal * PROBE_F);
                let looks_out = outside.seen(on, normal, eaves::REACH);
                let looks_in = !looks_out && outside.in_one_cell(on, normal, 1.0);
                if looks_out || looks_in {
                    tried.outward += usize::from(looks_out);
                    tried.inward += usize::from(looks_in);
                    if indoors(axes::point(probe)) == looks_out {
                        tried.wrong.push(format!(
                            "the wall at {on} looking {normal}{}",
                            if looks_out {
                                " at the open air is drawn indoors"
                            } else {
                                " into her is drawn in the open air"
                            }
                        ));
                    }
                }
                up += SPACING;
            }
            across += SPACING;
        }
    }

    tried
}

/// Where the open air is, worked out on its own, apart from Eaves.
struct Outside {
    layout: Arc<ShipLayout>,
    cells: CellMap,
    shell: HullShape,
    rooms: RoomSpace,
    /// By the square metre of her plan they reach into.
    blockers: HashMap<(i64, i64), Vec<usize>>,
    platforms: HashMap<(i64, i64), Vec<usize>>,
    /// Kept for the last place asked: a wall's points athwartships share one place and height.
    keel: Cell<Option<(f64, f64)>>,
    breadth: [Cell<Option<(f64, f64, f64)>>; 2],
}

const STEP: f64 = 0.025;

fn square(x: f64, z: f64) -> (i64, i64) {
    (x.floor() as i64, z.floor() as i64)
}

fn file(index: &mut HashMap<(i64, i64), Vec<usize>>, item: usize, low: Vec2, high: Vec2) {
    for x in low.x.floor() as i64..=high.x.floor() as i64 {
        for z in low.y.floor() as i64..=high.y.floor() as i64 {
            index.entry((x, z)).or_default().push(item);
        }
    }
}

impl Outside {
    fn new(layout: &Arc<ShipLayout>) -> Outside {
        let mut blockers = HashMap::new();
        for (index, blocker) in layout.blockers.iter().enumerate() {
            let radius = Vec2::new(blocker.radius, blocker.radius);
            if blocker.shape == BlockerShape::Box {
                file(
                    &mut blockers,
                    index,
                    blocker.area.position,
                    blocker.area.end(),
                );
            } else {
                file(
                    &mut blockers,
                    index,
                    blocker.centre - radius,
                    blocker.centre + radius,
                );
            }
        }
        let mut platforms = HashMap::new();
        for (index, platform) in layout.platforms.iter().enumerate() {
            file(
                &mut platforms,
                index,
                platform.area.position,
                platform.area.end(),
            );
        }
        Outside {
            layout: Arc::clone(layout),
            // Walking every section for each point was most of a Titanic's asking.
            cells: CellMap::new_standing(Arc::clone(layout.structure.as_ref().unwrap()), true),
            shell: HullShape::of(layout),
            rooms: RoomSpace::new(Arc::clone(layout)),
            blockers,
            platforms,
            keel: Cell::new(None),
            breadth: [Cell::new(None), Cell::new(None)],
        }
    }

    fn covered(&self, at: Vec3) -> bool {
        cover::covered(Some(&self.cells), at)
    }

    fn seen(&self, on: Vec3, normal: Vec3, reach: f64) -> bool {
        let mut far = STEP;
        while far <= reach + 1e-9 {
            let at = on + (normal * far);
            if self.in_blocker(at, false) {
                return false;
            }

            if !self.covered(at) {
                // Open from the last step under cover to a hand's breadth past this one.
                let beyond = at + (normal * (eaves::CLEAR + STEP));
                if !eaves::open_air(&self.cells, &self.shell, at)
                    || !eaves::open_air(&self.cells, &self.shell, beyond)
                {
                    return false;
                }

                let mut over = far - STEP;
                while over <= far + eaves::CLEAR + STEP + 1e-9 {
                    let above = on + (normal * over);
                    if self.in_blocker(above, true) || self.under_deck(above) {
                        return false;
                    }
                    over += 0.005;
                }

                return true;
            }
            far += STEP;
        }

        false
    }

    /// Under cover, and in her rooms where over her sheer.
    fn in_one_cell(&self, on: Vec3, normal: Vec3, reach: f64) -> bool {
        let first = on + (normal * STEP);
        let cell = self.cells.cell_at(first);
        if cell == CellMap::NONE || !self.covered(first) || self.in_a_recess(first) {
            return false;
        }

        let mut far = STEP;
        while far <= reach + 1e-9 {
            let at = on + (normal * far);
            if self.cells.cell_at(at) != cell
                || self.in_blocker(at, false)
                || !self.within_shell(at)
            {
                return false;
            }

            // Over her sheer what no room holds is the open air, as the Godot game sorts it.
            if self.over_sheer(at) && !self.rooms.holds(at) {
                return false;
            }
            far += STEP;
        }

        true
    }

    /// In no room, and under the sky fore or aft of there with nothing between (ADR 0385).
    fn in_a_recess(&self, at: Vec3) -> bool {
        const DEEPEST: f64 = 7.5;
        let opens = |way: f64| {
            let mut far = 0.1;
            while far <= DEEPEST {
                let on = at + Vec3::new(way * far, 0.0, 0.0);
                if self.in_blocker(on, false) {
                    return false;
                }
                if !self.covered(on) {
                    return true;
                }
                far += 0.1;
            }
            false
        };
        !self.rooms.holds(at) && (opens(1.0) || opens(-1.0))
    }

    /// ShipDrawing::within(shell, at, 0) asked as it asks it, her keel and breadth kept.
    fn within_shell(&self, at: Vec3) -> bool {
        let keel = match self.keel.get() {
            Some((x, keel)) if x == at.x => keel,
            _ => {
                let keel = self.shell.keel(at.x);
                self.keel.set(Some((at.x, keel)));
                keel
            }
        };
        if keel.is_nan() || at.y < keel {
            return false;
        }

        let breadth = self.breadth(at.x, at.y, if at.z >= 0.0 { 1 } else { -1 });
        breadth.is_nan() || at.z.abs() <= breadth
    }

    /// eaves::over_sheer(shell, at), its breadth kept as within_shell keeps it.
    fn over_sheer(&self, at: Vec3) -> bool {
        let stations = &self.shell.stations;
        let x = at.x.min(stations[stations.len() - 1]).max(stations[0]);
        self.breadth(x, at.y, if at.z >= 0.0 { 1 } else { -1 })
            .is_nan()
    }

    fn breadth(&self, x: f64, y: f64, way: i32) -> f64 {
        let slot = &self.breadth[usize::from(way > 0)];
        match slot.get() {
            Some((kx, ky, breadth)) if kx == x && ky == y => breadth,
            _ => {
                let breadth = self.shell.breadth(x, y, way);
                slot.set(Some((x, y, breadth)));
                breadth
            }
        }
    }

    /// Asked `over`, under one too.
    fn in_blocker(&self, at: Vec3, over: bool) -> bool {
        let Some(near) = self.blockers.get(&square(at.x, at.z)) else {
            return false;
        };
        near.iter().any(|&index| {
            let blocker = &self.layout.blockers[index];
            let beside = if blocker.shape == BlockerShape::Box {
                let (low, high) = (blocker.area.position, blocker.area.end());
                at.x >= low.x && at.x < high.x && at.z >= low.y && at.z < high.y
            } else {
                Vec2::new(at.x - blocker.centre.x, at.z - blocker.centre.y).length()
                    < blocker.radius
            };
            beside
                && if over {
                    blocker.top > at.y
                } else {
                    at.y >= blocker.bottom && at.y < blocker.top
                }
        })
    }

    fn under_deck(&self, at: Vec3) -> bool {
        let Some(near) = self.platforms.get(&square(at.x, at.z)) else {
            return false;
        };
        near.iter().any(|&index| {
            let platform = &self.layout.platforms[index];
            let area = platform.area;
            platform.height > at.y
                && at.x >= area.position.x
                && at.x < area.end().x
                && at.z >= area.position.y
                && at.z < area.end().y
        })
    }
}

/// The owner's arms went black by day on her A deck, at 60.38, 9.69: in a cell, under her eaves.
#[test]
fn what_stands_on_her_promenade_is_lit_as_its_deck_is() {
    let layout = common::ship("titanic");
    let cells = CellMap::new_standing(Arc::clone(layout.structure.as_ref().unwrap()), true);
    let indoors = inside::Indoors::of(&layout).unwrap();
    let sorted = sorting::indoors(&layout).unwrap();
    for (x, z) in [(60.38, 9.69), (-10.0, 9.4), (2.5, -9.6), (30.0, 9.5)] {
        let chest = Vec3::new(x, 6.0, z);
        assert!(cover::covered(Some(&cells), chest), "{x}, {z} is in a cell");
        assert!(
            !sorted(axes::point(chest)),
            "her deck at {x}, {z} is out of doors"
        );
        assert!(
            !indoors.holds(Some(&cells), chest),
            "and so is what stands at {x}, {z}"
        );
        assert!(!inside::inside(Some(&indoors), Some(&cells), chest));
        assert!(
            inside::inside(None, Some(&cells), chest),
            "unsorted, by her cells alone"
        );
    }
    for at in [Vec3::new(-70.0, 9.5, 0.0), Vec3::new(30.0, 6.0, 0.0)] {
        assert!(indoors.holds(Some(&cells), at), "in her house at {}", at.x);
    }
    assert!(
        !indoors.holds(Some(&cells), Vec3::new(60.0, 10.0, -9.5)),
        "on her boat deck"
    );
}

/// A bench on her A deck, at 44, 9.5, stood a bare box in a black patch: its own box walled it in.
#[test]
fn a_bench_on_her_promenade_walls_nothing_in() {
    let layout = common::ship("titanic");
    let indoors = sorting::indoors(&layout).unwrap();
    for (y, what) in [(5.5 + PROBE_F, "the deck under"), (5.7, "the inside of")] {
        assert!(
            !indoors(axes::point_of(44.0, y, 9.5)),
            "{what} her bench is out of doors"
        );
    }
    let found = deck_furniture::of(&layout, Some(&*indoors));
    let benches = found.iter().filter(|f| f.piece == Piece::Bench);
    assert!(
        benches
            .clone()
            .any(|f| f.blocker.area.grow(-0.01).has_point(Vec2::new(44.0, 9.5))),
        "and is drawn as her bench"
    );
    assert!(benches.count() >= 12, "as the others of her promenades are");
}

/// The stairs from her boat deck land by an alcove in her A deck's house: it showed black by day.
#[test]
fn an_alcove_no_room_holds_off_her_deck_is_the_open_air() {
    let layout = common::ship("titanic");
    let indoors = sorting::indoors(&layout).unwrap();
    for z in [8.8, -8.8] {
        for y in [5.8, 7.0] {
            assert!(
                !indoors(axes::point_of(62.7, y, z)),
                "her alcove at z {z}, y {y}"
            );
        }
    }
    assert!(
        !indoors(axes::point_of(-21.0, 9.0, 6.0)),
        "the nook on her boat deck"
    );
    // A room's doorway onto a deck stays indoors: the wheelhouse, a pace in from its door.
    assert!(
        indoors(axes::point_of(62.76, 9.5, -3.76)),
        "in her wheelhouse"
    );
}

/// Her forecastle's slope climbs from 4.3125 at x 110.3125: under it her windlass room is.
#[test]
fn under_her_forecastles_slope_is_indoors_and_over_it_the_open_air() {
    let layout = common::ship("titanic");
    let indoors = sorting::indoors(&layout).unwrap();
    let slope = layout
        .ramps
        .iter()
        .find(|ramp| drawing::stair_steps::is_deck(ramp))
        .expect("her slope");
    for (x, z) in [(110.8, -6.0), (111.6, -6.0), (111.6, 0.5), (111.2, 7.0)] {
        let deck = slope.height_at(x, z);
        let under = deck - f64::from(her_measures::DECK_THICKNESS) - PROBE_F;
        assert!(indoors(axes::point_of(x, under, z)), "under it at {x}, {z}");
        let over = deck + PROBE_F;
        assert!(!indoors(axes::point_of(x, over, z)), "on it at {x}, {z}");
    }
}
