//! Water pouring through her openings (C4): Unity's PourPlanTests and PocketPlanTests. The
//! shader-compiles test is the client's; the made-once-and-hidden test is rewritten for the
//! frame's `Placed` sheets `InnerPours` hands out.

use crate::sinking_common;

use drawing::inner_pours::{InnerPours, Shape};
use drawing::pocket_plan;
use drawing::pour_plan::{self, Burst, Crossing, PourPlan, Sheet};
use sim::aabb::Aabb;
use sim::basis::Basis;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::ticks::Ticks;
use sim::transform3d::Transform3D;
use sim::vec3::Vec3;
use sinking_common::sim;
use std::collections::BTreeMap;
use std::sync::Arc;

/// How high over the sea the poses lift her, and how deep the sunk ones have her.
const LIFT: f64 = 50.0;
const DEEP: f64 = 200.0;
/// How far the levelled poses heel her, in degrees.
const HEEL: f64 = 12.0;

struct Steamer {
    structure: Arc<ShipStructure>,
    schedule: Arc<SinkSchedule>,
    /// A doorway between two of her cells drawn pouring, its index among the plan's openings,
    /// and its two sides.
    door: ShipOpening,
    index: usize,
    high: usize,
    low: usize,
}

fn steamer() -> Steamer {
    let (config, schedule) = sim("steamer", "1701");
    let structure = config.ship.structure.clone().unwrap();
    let passages = schedule.passages();
    for (index, opening) in passages.iter().enumerate() {
        if !pour_plan::drawn(opening) || opening.facing() == 1 || opening.joins.len() != 2 {
            continue;
        }

        let first = structure.cell_named(&opening.joins[0]);
        let second = structure.cell_named(&opening.joins[1]);
        if first == -1 || second == -1 {
            continue;
        }

        return Steamer {
            door: opening.clone(),
            index,
            high: first as usize,
            low: second as usize,
            structure,
            schedule,
        };
    }

    panic!("a doorway between two of her cells, drawn pouring");
}

impl Steamer {
    fn plan(&self) -> PourPlan {
        PourPlan::new(
            Arc::clone(&self.structure),
            &self.schedule.passages(),
            self.schedule.failing(),
            None,
        )
    }

    /// Her upright, LIFT over the sea, every cell dry at its floor — but the door's high side,
    /// its water at the door's top when wet.
    fn upright(&self, wet: bool) -> ShipPose {
        let mut pose = ShipPose::new(
            -LIFT,
            0.0,
            0.0,
            Transform3D::new(Basis::IDENTITY, Vec3::new(0.0, LIFT, 0.0)),
        );
        pose.levels = self
            .structure
            .cells
            .iter()
            .map(|cell| cell.low.y + LIFT)
            .collect();
        if wet {
            pose.levels[self.high] = self.door.centre.y + self.door.size.y * 0.5 + LIFT;
        }

        pose
    }

    /// Her heeled HEEL, LIFT over the sea, every cell dry but the door's two sides, both at the
    /// world height of its middle — the high side's raised over it.
    fn levelled(&self, raised: f64) -> ShipPose {
        let turned = Transform3D::new(
            Basis::from_axis_angle(Vec3::RIGHT, SimMath::deg_to_rad(HEEL)),
            Vec3::new(0.0, LIFT, 0.0),
        );
        let mut pose = ShipPose::new(-LIFT, 0.0, HEEL, turned);
        pose.levels = self
            .structure
            .cells
            .iter()
            .map(|cell| pose.world_height(cell.low) - 10.0)
            .collect();
        let level = pose.world_height(self.door.centre);
        pose.levels[self.low] = level;
        pose.levels[self.high] = level + raised;
        pose
    }

    /// Her upright, DEEP under the sea, every cell dry — or, flooded, level with the sea.
    fn sunk(&self, flooded: bool) -> ShipPose {
        let mut pose = ShipPose::new(
            DEEP,
            0.0,
            0.0,
            Transform3D::new(Basis::IDENTITY, Vec3::new(0.0, -DEEP, 0.0)),
        );
        pose.levels = self
            .structure
            .cells
            .iter()
            .map(|cell| if flooded { 0.0 } else { cell.low.y - DEEP })
            .collect();
        pose
    }
}

/// The openings pouring at a share of the way between two poses, each with its sheet; and the
/// air blown out, into bursts.
fn pouring(
    plan: &mut PourPlan,
    then: &Arc<ShipPose>,
    now: &Arc<ShipPose>,
    alpha: f64,
    bursts: &mut Vec<Burst>,
) -> BTreeMap<usize, Sheet> {
    let levels: Vec<f64> = (0..now.levels.len())
        .map(|cell| then.levels[cell] + (now.levels[cell] - then.levels[cell]) * alpha)
        .collect();
    let up = now.transform.basis.row1;
    let rise = then.transform.origin.y + (now.transform.origin.y - then.transform.origin.y) * alpha;
    plan.find(then, now, &levels, up, rise, bursts);
    let mut found = BTreeMap::new();
    for index in plan.wet().to_vec() {
        if let Some(sheet) = plan.plan(index, &levels, now, up, rise, bursts) {
            found.insert(index, sheet);
        }
    }

    found
}

fn pours(plan: &mut PourPlan, then: ShipPose, now: ShipPose, alpha: f64) -> BTreeMap<usize, Sheet> {
    pouring(
        plan,
        &Arc::new(then),
        &Arc::new(now),
        alpha,
        &mut Vec::new(),
    )
}

fn holds(aabb: Aabb, point: Vec3) -> bool {
    let slack = 1e-9;
    let end = aabb.end();
    (0..3)
        .all(|axis| point[axis] >= aabb.position[axis] - slack && point[axis] <= end[axis] + slack)
}

#[test]
fn dry_at_both_poses_nothing_pours() {
    let s = steamer();
    assert!(pours(&mut s.plan(), s.upright(false), s.upright(false), 0.5).is_empty());
}

#[test]
fn wet_at_both_poses_its_door_pours_into_the_drier_side() {
    let s = steamer();
    let found = pours(&mut s.plan(), s.upright(true), s.upright(true), 0.0);
    let sheet = found.get(&s.index).expect("the door pours");
    let low = &s.structure.cells[s.low];
    let axis = s.door.facing() as usize;
    let into = (low.low[axis] + low.high[axis]) * 0.5 - s.door.centre[axis];
    assert!(
        sheet.normal[axis] * into > 0.0,
        "out of the door into the lower side"
    );
    assert!(((sheet.middle - s.door.centre)[axis].abs() - pour_plan::OFF_WALL).abs() < 1e-9);
    assert!(
        (sheet.width - pour_plan::width_of(&s.door)).abs() < 1e-9,
        "as wide as the doorway"
    );
    let top = s.door.centre.y + s.door.size.y * 0.5;
    assert!(
        (sheet.middle.y + sheet.tall * 0.5 - top).abs() < 1e-6,
        "from the door's top"
    );
    assert!(
        (sheet.middle.y - sheet.tall * 0.5 - low.low.y).abs() < 1e-6,
        "to the floor under it"
    );
    assert_eq!(
        sheet.strength, 1.0,
        "a door's height of water falling: a solid sheet"
    );
    assert!((0.0..=pour_plan::MOST_THROW).contains(&sheet.thrown));
    assert_eq!(
        sheet.crossing,
        Crossing::None,
        "a doorway's pour is one sheet"
    );
    let span = Aabb::new(s.door.centre - s.door.size * 0.5, s.door.size);
    assert_eq!(
        sheet.room,
        pour_plan::room_of(&s.structure, s.low as i32, span),
        "kept in its cell"
    );
    assert!(
        (sheet.lands.y - (low.low.y + pour_plan::FROTH_LIFT)).abs() < 1e-6,
        "froth on the floor"
    );
}

#[test]
fn wet_only_at_the_later_pose_it_pours_once_its_water_has_risen() {
    let s = steamer();
    let mut plan = s.plan();
    let (dry, wet) = (Arc::new(s.upright(false)), Arc::new(s.upright(true)));
    let mut bursts = Vec::new();
    assert!(
        !pouring(&mut plan, &dry, &wet, 0.0, &mut bursts).contains_key(&s.index),
        "dry at the tick drawn from"
    );
    assert!(
        pouring(&mut plan, &dry, &wet, 1.0, &mut bursts).contains_key(&s.index),
        "poured by the next tick"
    );
}

#[test]
fn a_pour_stops_once_its_door_is_dry_the_whole_tick() {
    let s = steamer();
    let mut plan = s.plan();
    assert!(!pours(&mut plan, s.upright(true), s.upright(true), 0.0).is_empty());
    assert!(pours(&mut plan, s.upright(false), s.upright(false), 0.0).is_empty());
}

#[test]
fn water_over_every_top_since_last_drawn_bursts_though_nothing_pours() {
    let s = steamer();
    let mut plan = s.plan();
    let mut bursts = Vec::new();
    let dry = Arc::new(s.sunk(false));
    pouring(&mut plan, &dry, &dry, 0.0, &mut bursts);
    assert!(bursts.is_empty(), "dry: no air out");
    let full = Arc::new(s.sunk(true));
    assert!(
        pouring(&mut plan, &full, &full, 0.0, &mut bursts).is_empty(),
        "nothing pours"
    );
    assert!(!bursts.is_empty(), "her air out");
    assert!(
        bursts.iter().all(|b| b.cell != pour_plan::SEA),
        "on a cell's water, never the sea's"
    );
    let blown = bursts.len();
    pouring(&mut plan, &full, &full, 0.0, &mut bursts);
    assert_eq!(bursts.len(), blown, "the same poses again: blown once");
}

#[test]
fn strength_reads_the_flow_before_the_fall() {
    assert_eq!(
        pour_plan::strength(0.5, -1.0, 1.0),
        0.5,
        "no flow: half a metre falling"
    );
    assert_eq!(
        pour_plan::strength(0.5, pour_plan::FLOW_FULL, 1.0),
        1.0,
        "a full flow"
    );
    assert_eq!(
        pour_plan::strength(2.0, 0.0, 1.0),
        pour_plan::THINNEST,
        "nothing passing"
    );
    assert!((pour_plan::strength(2.0, pour_plan::FLOW_FULL * 0.6, 2.0) - 0.3).abs() < 1e-9);
}

#[test]
fn a_pour_is_as_strong_as_the_water_passing_it() {
    let s = steamer();
    let passages = s.schedule.passages();
    let names: Vec<String> = passages.iter().map(|o| o.name.clone()).collect();
    for share in [0.0, 0.5, 2.0] {
        let mut flowing = s.upright(true);
        flowing.passages = names.clone();
        flowing.flows = passages
            .iter()
            .map(|opening| share * pour_plan::FLOW_FULL * pour_plan::width_of(opening))
            .collect();
        let found = pours(&mut s.plan(), flowing.clone(), flowing, 0.0);
        let expected = share.clamp(pour_plan::THINNEST, 1.0);
        assert!(
            (found[&s.index].strength - expected).abs() < 1e-9,
            "{share} of a full flow"
        );
    }
}

#[test]
fn a_heeled_doorway_pours_only_once_one_side_stands_pours_over_the_other() {
    let s = steamer();
    assert!(!pours(&mut s.plan(), s.levelled(0.0), s.levelled(0.0), 0.0).contains_key(&s.index));
    let under = s.levelled(pour_plan::POURS - 0.001);
    assert!(!pours(&mut s.plan(), under.clone(), under, 0.0).contains_key(&s.index));
    let over = s.levelled(pour_plan::POURS + 0.01);
    let world_up = over.transform.basis.row1;
    let found = pours(&mut s.plan(), over.clone(), over, 0.0);
    let sheet = found.get(&s.index).expect("past POURS higher: it pours");
    assert!(
        sheet.up.distance_to(world_up) < 1e-9,
        "falling along the world's down"
    );
    assert!(sheet.across.dot(world_up).abs() < 1e-9, "across it level");
    assert!(sheet.normal.dot(world_up).abs() < 1e-9, "out of it level");
    assert!(
        sheet.normal.dot(sheet.across).abs() < 1e-9,
        "square to each other"
    );
}

#[test]
fn a_watertight_door_pours_through_what_its_leaf_has_not_covered() {
    let s = steamer();
    let whole = pours(&mut s.plan(), s.upright(true), s.upright(true), 0.0)[&s.index].width;
    let mut shutting = s.upright(true);
    shutting.doors_shut.insert(s.door.name.clone(), 0.75);
    let found = pours(&mut s.plan(), shutting.clone(), shutting.clone(), 0.0);
    assert!(
        (found[&s.index].width - whole * 0.25).abs() < 1e-9,
        "a quarter open, a quarter as wide"
    );
    shutting.doors_shut.insert(s.door.name.clone(), 1.0);
    assert!(
        !pours(&mut s.plan(), shutting.clone(), shutting.clone(), 0.0).contains_key(&s.index),
        "shut"
    );
    shutting.opened.insert(s.door.name.clone(), 2);
    let found = pours(&mut s.plan(), shutting.clone(), shutting, 0.0);
    assert!(
        (found[&s.index].width - whole).abs() < 1e-9,
        "burst: all of it"
    );
}

#[test]
fn what_is_shut_until_it_fails_pours_only_once_it_gives_way_a_trickle_while_it_leaks() {
    let s = steamer();
    let failing = s.schedule.failing();
    let (at, panel, high) = failing
        .iter()
        .enumerate()
        .find_map(|(at, opening)| {
            if opening.facing() == 1 || opening.joins.len() != 2 || !pour_plan::drawn(opening) {
                return None;
            }

            let first = s.structure.cell_named(&opening.joins[0]);
            (first != -1 && s.structure.cell_named(&opening.joins[1]) != -1)
                .then(|| (at, opening.clone(), first as usize))
        })
        .expect("something between two of her cells that holds until it fails");
    let mut plan = s.plan();
    let index = s.schedule.passages().len() + at;
    let mut held = s.upright(false);
    held.levels[high] = panel.centre.y + panel.size.y * 0.5 + LIFT;
    let held = Arc::new(held);
    let mut bursts = Vec::new();
    assert!(
        !pouring(&mut plan, &held, &held, 0.0, &mut bursts).contains_key(&index),
        "holding"
    );
    let mut leaking = s.upright(false);
    leaking.levels[high] = held.levels[high];
    leaking.opened.insert(panel.name.clone(), 1);
    let leaking = Arc::new(leaking);
    let found = pouring(&mut plan, &held, &leaking, 1.0, &mut bursts);
    let along = if panel.facing() == 0 { 2 } else { 0 };
    let sheet = found.get(&index).expect("leaking: it pours");
    assert!(
        (sheet.width - panel.size[along] * pour_plan::TRICKLE).abs() < 1e-9,
        "a trickle"
    );
    let mut given = s.upright(false);
    given.levels[high] = held.levels[high];
    given.opened.insert(panel.name.clone(), 2);
    let found = pouring(&mut plan, &leaking, &Arc::new(given), 1.0, &mut bursts);
    assert!(
        (found[&index].width - panel.size[along]).abs() < 1e-9,
        "given way: all of it"
    );
}

#[test]
fn a_wells_open_top_is_never_drawn_pouring() {
    let (config, schedule) = sim("trawler", "1701");
    let structure = config.ship.structure.clone().unwrap();
    let passages = schedule.passages();
    let top = passages
        .iter()
        .position(pour_plan::open_top)
        .expect("the trawler's working deck is open to the sky");
    assert!(!pour_plan::drawn(&passages[top]));
    let well = passages[top]
        .joins
        .iter()
        .map(|place| structure.cell_named(place))
        .max()
        .unwrap();
    let turned = Transform3D::new(
        Basis::from_axis_angle(Vec3::RIGHT, SimMath::deg_to_rad(28.0)),
        Vec3::ZERO,
    );
    let mut pose = ShipPose::new(0.0, 0.0, 28.0, turned);
    pose.levels = structure
        .cells
        .iter()
        .map(|c| pose.world_height(c.low) - 10.0)
        .collect();
    pose.levels[well as usize] = -0.1;
    let mut plan = PourPlan::new(Arc::clone(&structure), &passages, schedule.failing(), None);
    assert!(
        !pours(&mut plan, pose.clone(), pose, 0.0).contains_key(&top),
        "no sheet from its middle"
    );
}

#[test]
fn a_hatchs_pour_on_a_heeled_ship_is_kept_in_the_hold_under_it() {
    let (config, schedule) = sim("freighter", "7");
    let structure = config.ship.structure.clone().unwrap();
    let mut plan = PourPlan::new(
        Arc::clone(&structure),
        &schedule.passages(),
        schedule.failing(),
        None,
    );
    let index = plan
        .openings()
        .iter()
        .position(|o| o.kind == OpeningKind::Hatch && o.joins.iter().any(|j| j == ShipOpening::SKY))
        .expect("the freighter has a hatch open to the sky");
    let hatch = plan.openings()[index].clone();
    let turned = Transform3D::new(
        Basis::from_axis_angle(Vec3::RIGHT, SimMath::deg_to_rad(-20.0)),
        Vec3::new(0.0, -1.5, 0.0),
    );
    let mut pose = ShipPose::new(1.5, 0.0, -20.0, turned);
    pose.levels = structure
        .cells
        .iter()
        .map(|c| pose.world_height(c.low) - 10.0)
        .collect();
    pose.opened.insert(hatch.name.clone(), 2);
    assert!(
        pose.world_height(hatch.centre) < 0.0,
        "its middle is under the sea"
    );
    let found = pours(&mut plan, pose.clone(), pose, 0.0);
    let sheet = found.get(&index).expect("the sea pours down through it");
    assert_eq!(
        sheet.crossing,
        Crossing::Deck,
        "a second sheet across a hole in a deck"
    );
    assert!(sheet.outdoor, "lit by the sky it pours in from");
    assert!(
        (sheet.room.end().y - hatch.centre.y).abs() < 1e-6,
        "kept under her deck"
    );
    assert!(
        holds(sheet.room, hatch.centre + Vec3::new(0.0, -0.5, 0.0)),
        "drawn in the hold under it"
    );
    assert!(
        holds(sheet.room, sheet.middle),
        "where its own middle hangs"
    );
}

#[test]
fn a_pours_room_is_the_cell_it_falls_into_and_everywhere_for_the_sea() {
    let s = steamer();
    let plan = s.plan();
    let mut seen = 0;
    for (index, opening) in plan.openings().iter().enumerate() {
        for side in 0..2 {
            let cell = plan.side(index, side);
            let room = plan.room(index, side);
            if cell == pour_plan::SEA {
                assert_eq!(room, pour_plan::ANYWHERE, "{}: into the sea", opening.name);
                continue;
            }

            let own = &s.structure.cells[cell as usize];
            assert!(
                holds(room, own.low) && holds(room, own.high),
                "{}: all of {}",
                opening.name,
                own.name
            );
            assert!(
                holds(room, opening.centre),
                "{}: and its opening",
                opening.name
            );
            seen += 1;
        }
    }

    assert!(seen > 0, "she has openings into her cells");
}

#[test]
fn the_sea_jets_in_through_her_portholes_as_she_lists_to_them() {
    let s = steamer();
    let mut plan = s.plan();
    let mut bursts = Vec::new();
    let then = s.schedule.pose_at(Ticks::from_seconds(299.0));
    let now = s.schedule.pose_at(Ticks::from_seconds(300.0));
    let (up, rise) = (now.transform.basis.row1, now.transform.origin.y);
    plan.find(&then, &now, &now.levels, up, rise, &mut bursts);
    let mut jets = 0;
    for index in plan.wet().to_vec() {
        let opening = plan.openings()[index].clone();
        if opening.kind != OpeningKind::Porthole {
            continue;
        }

        let Some(sheet) = plan.plan(index, &now.levels, &now, up, rise, &mut bursts) else {
            continue;
        };
        jets += 1;
        assert_eq!(
            sheet.crossing,
            Crossing::Round,
            "{}: a round jet",
            opening.name
        );
        assert!(
            sheet.thrown > 0.3,
            "{}: thrown out by the sea over it",
            opening.name
        );
        assert!(
            sheet.normal.z * opening.centre.z < 0.0,
            "{}: inward",
            opening.name
        );
        assert!(
            (sheet.middle.z - opening.centre.z) * opening.centre.z < 0.0,
            "{}: inside her",
            opening.name
        );
    }

    assert!(
        jets >= 2,
        "her starboard engine room portholes jet at 5:00 (seed 1701)"
    );
}

/// Drawn, a pour's sheets stand where the plan hangs them, its froth with them, and dry they
/// are no longer drawn.
#[test]
fn its_sheets_stand_where_the_plan_hangs_them_and_go_when_dry() {
    let s = steamer();
    let mut pours_drawn = InnerPours::new(s.plan(), None);
    let wet = Arc::new(s.upright(true));
    let up = wet.transform.basis.row1;
    pours_drawn.show(&wet.levels, &wet, &wet, up, LIFT, 0.02);
    let drawn: Vec<_> = pours_drawn
        .pours()
        .placed
        .iter()
        .filter(|p| p.opening == s.index as i32)
        .cloned()
        .collect();
    let falls: Vec<_> = drawn.iter().filter(|p| p.shape == Shape::Fall).collect();
    assert_eq!(falls.len(), 1, "its sheet, and no crossing for a doorway");
    assert_eq!(
        drawn.iter().filter(|p| p.shape == Shape::Patch).count(),
        1,
        "its froth"
    );
    let planned = pours(&mut s.plan(), s.upright(true), s.upright(true), 0.0)[&s.index];
    let fall = falls[0];
    assert!(
        fall.at.distance_to(planned.middle) < 1e-9,
        "where the plan hangs it"
    );
    assert!((fall.size.x - planned.width).abs() < 1e-9);
    assert!((fall.size.y - planned.tall).abs() < 1e-9);
    assert!(
        fall.forward.dot(planned.normal) > 0.999,
        "facing into the side it falls into"
    );
    assert!(
        fall.right.cross(fall.up).distance_to(fall.forward) < 1e-9,
        "a proper turn"
    );
    assert!(pours_drawn.pouring(s.index));

    let dry = Arc::new(s.upright(false));
    pours_drawn.show(&dry.levels, &dry, &dry, up, LIFT, 0.02);
    assert!(!pours_drawn.pouring(s.index), "dry: not drawn");
    assert!(pours_drawn
        .pours()
        .placed
        .iter()
        .all(|p| p.opening != s.index as i32));
}

// --- PocketPlanTests: on the steamer, seed 1701, whose forward hold traps its air at 06:02 and
// lets it out at 07:01.7, and whose deckhouse cabins hold theirs from 07:52.

fn pockets(s: &Steamer) -> pocket_plan::PocketPlan {
    pocket_plan::PocketPlan::new(
        Arc::clone(&s.structure),
        s.schedule.passages(),
        s.schedule.failing().to_vec(),
    )
}

fn found(
    plan: &mut pocket_plan::PocketPlan,
    pose: &Arc<ShipPose>,
    leaks: &mut Vec<pocket_plan::Bubbles>,
    vents: &mut Vec<Burst>,
) {
    let (up, rise) = (pose.transform.basis.row1, pose.transform.origin.y);
    plan.find(pose, &pose.levels, up, rise, leaks, vents);
}

#[test]
fn a_frame_walks_the_cells_held_now_and_last() {
    let mut walk = Vec::new();
    pocket_plan::walk(&[2, 5, 9], &[1, 5, 12], &mut walk);
    assert_eq!(walk, vec![1, 2, 5, 9, 12]);
    pocket_plan::walk(&[], &[4], &mut walk);
    assert_eq!(
        walk,
        vec![4],
        "a pocket just gone is walked once more, to vent"
    );
}

#[test]
fn her_forward_hold_leaks_its_air_up_through_the_sea() {
    let s = steamer();
    let pose = s.schedule.pose_at(Ticks::from_seconds(390.0));
    let hold = s.structure.cell_named("hold_fwd_top");
    assert!(
        pose.pockets[hold as usize] > 0.0,
        "seed 1701 traps air in her forward hold"
    );
    let (mut leaks, mut vents) = (Vec::new(), Vec::new());
    found(&mut pockets(&s), &pose, &mut leaks, &mut vents);
    let bubbles = leaks
        .iter()
        .find(|leak| leak.cell == hold)
        .expect("its bubbles");
    assert!(bubbles.outdoor, "over her sunk forecastle, on the sea");
    assert!(
        (pose.world_height(bubbles.at) - pour_plan::FROTH_LIFT).abs() < 1e-6,
        "on the sea's face"
    );
    assert!(vents.is_empty());
    assert!(leaks.len() <= pocket_plan::LEAKS);
}

#[test]
fn her_forward_holds_air_bursts_out_as_it_goes_free() {
    let s = steamer();
    let mut plan = pockets(&s);
    let hold = s.structure.cell_named("hold_fwd_top") as usize;
    let (mut leaks, mut vents) = (Vec::new(), Vec::new());
    let mut freed = None;
    for tick in Ticks::from_seconds(415.0)..Ticks::from_seconds(425.0) {
        let pose = s.schedule.pose_at(tick);
        leaks.clear();
        found(&mut plan, &pose, &mut leaks, &mut vents);
        if pose.pockets[hold] <= 0.0 {
            freed = Some(tick);
            break;
        }
    }

    assert!(freed.is_some(), "the air is let out by 07:05");
    assert_eq!(vents.len(), 1, "one burst, as it goes free");
    assert_eq!(vents[0].width, pocket_plan::VENT_BURST);
}

#[test]
fn an_eye_in_a_pocket_is_lit_from_under_its_water() {
    let s = steamer();
    let pose = s.schedule.pose_at(Ticks::from_seconds(480.0));
    let cabins = s.structure.cell_named("deckhouse_cabins") as usize;
    assert!(pose.pockets[cabins] > 0.0);
    let plan = pockets(&s);
    let (up, rise) = (pose.transform.basis.row1, pose.transform.origin.y);
    let eye = Vec3::new(-4.3, 0.0, 0.0) + up.normalized() * 1.6;
    let (at, reach) = plan.lit(&pose, &pose.levels, up, rise, eye).expect("lit");
    assert!(
        (up.dot(at) + rise - (pose.levels[cabins] + pour_plan::FROTH_LIFT)).abs() < 1e-6,
        "on its water"
    );
    assert!((pocket_plan::REACH_LEAST..=pocket_plan::REACH_MOST).contains(&reach));
    assert!(
        plan.lit(&pose, &pose.levels, up, rise, Vec3::new(-20.0, 3.0, 0.0))
            .is_none(),
        "out on her poop, no pocket"
    );
}
