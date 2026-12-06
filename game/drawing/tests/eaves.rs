//! What looks out of her is drawn in the open air (ShipDrawing::indoors, Eaves; Unity's
//! `EavesTests`): a cell's box reaches out to its roof's edge, past its walls, and a wall's
//! outside face once asked about a point in that strip and went indoors, where the sky does
//! not light it — black with the sun behind it (#153). Her body's faces and her models' parts
//! are sorted by the same question.

mod common;

use drawing::axes;
use drawing::cover;
use drawing::eaves;
use drawing::hull_shape::HullShape;
use drawing::mesh_builder::PROBE;
use drawing::room_space::RoomSpace;
use drawing::ship_drawing::{self, BLOCKER_SHORT, GEAR_HEIGHT};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

/// How far apart the points a wall is tried at stand, in metres.
const SPACING: f64 = 0.5;
const PROBE_F: f64 = PROBE as f64;

#[test]
fn the_aft_wall_of_her_second_class_house_looks_at_the_open_air() {
    let layout = common::ship("titanic");
    let indoors = ship_drawing::indoors(&layout).unwrap();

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

/// Her A deck's house stands most of a metre in from the side of its cell, and past that side
/// lies her promenade, roofed by her boat deck and open at its side to the sea: the house's
/// outside walls look out at it and are drawn in the open air, not black on the indoor layer
/// (#187); inside the house is still indoors.
#[test]
fn her_promenade_under_her_boat_deck_looks_at_the_open_air() {
    let indoors = ship_drawing::indoors(&common::ship("titanic")).unwrap();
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

/// Forward of her lounge her A deck's house steps in to her corridor's wall, five metres inside
/// her A deck's cell, and before it, as far forward as its screen, lies her promenade, which no
/// room holds: its face is drawn in the open air, as the Godot game draws it (her rooms, not
/// her cells, say what is indoors over her weather deck; #204); her corridor behind it is
/// indoors.
#[test]
fn what_no_room_holds_on_her_promenade_is_the_open_air() {
    let indoors = ship_drawing::indoors(&common::ship("titanic")).unwrap();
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

/// Forward of that her A deck's promenade is screened, a wall along her side windowed to the
/// sea, and no room holds it either: the Godot game draws it in the open air as it draws the
/// rest of her promenade, and so is it drawn here, not black on the indoor layer (#228) — her
/// corridor's wall and the house's beyond the grand staircase look out at it, and her corridor
/// and the house are still indoors.
#[test]
fn her_screened_promenade_is_the_open_air() {
    let indoors = ship_drawing::indoors(&common::ship("titanic")).unwrap();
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

/// How many points of a ship's walls at the least are tried looking each way, so a change that
/// left the test asking little would fail it: about half of what each is tried at.
fn least(name: &str) -> (usize, usize) {
    match name {
        "barque" => (40, 1500),
        "ferry" => (140, 3000),
        "freighter" => (450, 2700),
        "small_titanic" => (1100, 80000),
        "steamer" => (140, 2400),
        "titanic" => (1800, 160000),
        "trawler" => (80, 750),
        "tug" => (35, 700),
        other => panic!("no least for {other}"),
    }
}

/// How many threads at the most share a ship's walls out between them.
const WORKERS: usize = 8;

/// What one wall was tried at: how many of its points look each way, and where it is drawn wrong.
#[derive(Default)]
struct Tried {
    outward: usize,
    inward: usize,
    wrong: Vec<String>,
}

/// Every wall of every ship, tried every half metre along it and up it: where what stands
/// before it within Eaves' REACH is the open air (Outside), the face there is drawn in the open
/// air; where a metre before it is one cell of hers and nothing else, it is drawn indoors.
#[test]
fn every_wall_looks_into_what_stands_before_it() {
    // Every ship of her fleet with cells: Unity's fleet had no flat deck, a test ship of no
    // structure.
    for name in common::FLEET.iter().filter(|name| **name != "flat_deck") {
        let name = *name;
        let started = Instant::now();
        let layout = common::ship(name);
        assert!(ship_drawing::indoors(&layout).is_some(), "{name} has cells");
        let walls: Vec<&ShipBlocker> = layout
            .blockers
            .iter()
            .filter(|wall| {
                wall.shape == BlockerShape::Box && wall.top - wall.bottom >= GEAR_HEIGHT as f64
            })
            .collect();

        // The walls shared out in turn between workers, each with its own sorting and its own
        // Outside, and their answers read back in the walls' order.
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
                        let indoors = ship_drawing::indoors(layout).unwrap();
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

/// One wall tried every half metre along each face and up it: where what stands before it
/// within Eaves' REACH is the open air (Outside), the face there must be drawn in the open air;
/// where a metre before it is one cell of hers and nothing else, indoors.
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

/// Where the open air is, worked out on its own: a point in none of her cells and over her
/// sheer (eaves::open_air) for a hand's breadth on, with no deck and no blocker of hers over
/// it; and what a wall sees before it, a step at a time, as far as it stands clear of her
/// blockers.
struct Outside {
    layout: Arc<ShipLayout>,
    cells: CellMap,
    shell: HullShape,
    rooms: RoomSpace,
    /// Her blockers and decks, by index, by the square metre of her plan they reach into.
    blockers: HashMap<(i64, i64), Vec<usize>>,
    platforms: HashMap<(i64, i64), Vec<usize>>,
    /// Her keel kept for the last place along her it was looked up at, and her breadth each
    /// side for the last place and height: a wall's points looking athwartships all stand at
    /// one place along her and one height, and ask her shell once between them.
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
            // Her sections as they stand, as her drawing reads them: walking every one of them
            // for each point was most of a Titanic's asking (#312).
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

    /// Whether the open air stands before a point within a reach, no blocker between.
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

    /// Whether all that stands before a point for a reach is one cell of hers, under cover, and
    /// in her rooms where over her sheer.
    fn in_one_cell(&self, on: Vec3, normal: Vec3, reach: f64) -> bool {
        let first = on + (normal * STEP);
        let cell = self.cells.cell_at(first);
        if cell == CellMap::NONE || !self.covered(first) {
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

            // Over her sheer what no room of hers holds is the open air, as the Godot game
            // sorts it by her rooms: a promenade inside a cell's box (#204).
            if self.over_sheer(at) && !self.rooms.holds(at) {
                return false;
            }
            far += STEP;
        }

        true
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

    /// Whether a point is in one of her blockers, or, asked over, under one.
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
