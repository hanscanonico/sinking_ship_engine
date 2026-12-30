//! The sinking's cues (C4): Unity's planner tests, less those of `DeckWetness` and `GashFx`.

use crate::sinking_common;

use drawing::collapse_planner::{self, CollapsePlanner};
use drawing::cover::covered;
use drawing::failure_planner::{self, FailurePlanner};
use drawing::fx_cue::{FxCue, Kind, MachineryCues, Piece, What};
use drawing::fx_pieces::{self, whole};
use drawing::gash_planner as gash;
use drawing::gash_planner::GashPlanner;
use drawing::sea_planner::{self, SeaPlanner};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_fitting::ShipFitting;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::snapshot_field::SnapValue;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sinking_common::{at_tick, sim};
use std::collections::HashSet;
use std::sync::Arc;

fn of(cues: &[FxCue], kind: Kind) -> Vec<FxCue> {
    cues.iter()
        .filter(|cue| cue.what == kind)
        .cloned()
        .collect()
}

fn rise(cue: &FxCue) -> f64 {
    match cue.what {
        What::Spray { rise }
        | What::Splash { rise, .. }
        | What::Strike { rise }
        | What::Mist { rise }
        | What::Spurt { rise }
        | What::Jet { rise, .. } => rise,
        _ => panic!("nothing thrown: {}", cue.describe()),
    }
}

fn source(cue: &FxCue) -> usize {
    match cue.what {
        What::Jet { source, .. } | What::Boil { source } => source as usize,
        _ => panic!("not out of the gash: {}", cue.describe()),
    }
}

fn event(kind: EventKind, tick: i32) -> SimEvent {
    SimEvent::new(kind, tick, -1)
}

/// For the planners' cough (C2's MachineryPlanner's part).
struct Standing(Vec3);

impl MachineryCues for Standing {
    fn funnel(&self) -> Option<Vec3> {
        Some(self.0)
    }

    fn funnel_fitting(&self) -> Option<&ShipFitting> {
        None
    }

    fn standing(&self, _pose: &ShipPose, _tick: i32) -> bool {
        true
    }

    fn plan(&mut self, _from: i32, _tick: i32, _events: &[SimEvent], _cues: &mut Vec<FxCue>) {}
}

fn over_a_deck(layout: &ShipLayout, point: Vec3) -> bool {
    layout.platforms.iter().any(|platform| {
        platform
            .area
            .grow(0.05)
            .has_point(Vec2::new(point.x, point.z))
    })
}

// --- CollapsePlannerTests ---

#[test]
fn a_collapse_bursts_and_throws_its_wreckage_overboard() {
    let (config, schedule) = sim("steamer", "1701");
    let planner = CollapsePlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let tick = Ticks::RATE * 60;
    assert!(whole(&schedule.pose_at(tick)));
    let mut cues = Vec::new();
    let mut collapsed = event(EventKind::PlatformCollapsed, tick);
    collapsed.platform = "bridge".into();
    let funnel = Standing(Vec3::new(0.0, 10.0, 0.0));
    planner.plan(tick - 1, tick, &[collapsed], Some(&funnel), &mut cues);
    for kind in [Kind::Cloud, Kind::Splinters, Kind::Chunks, Kind::Planks] {
        assert_eq!(of(&cues, kind).len(), 1, "{kind:?} from the bridge");
    }

    assert_eq!(
        of(&cues, Kind::Belch).len(),
        1,
        "the funnel shudders out a cough of soot"
    );
    assert!(
        of(&cues, Kind::Cloud)[0].position.y > 4.7,
        "billowing up over where the bridge stood"
    );
    assert_eq!(
        of(&cues, Kind::Planks)[0].radius,
        collapse_planner::DEBRIS_REACH
    );
    let chunks = &of(&cues, Kind::Chunks)[0];
    assert!(
        (chunks.radius - (4.7 - 2.5)).abs() < 0.001,
        "down to the boat deck"
    );
    assert!(chunks.end.x * chunks.end.z > 1.0, "across the bridge");
    let thrown = of(&cues, Kind::Flotsam);
    assert_eq!(
        thrown.len(),
        2 * collapse_planner::COLLAPSE_PIECES as usize,
        "each way"
    );
    for piece in thrown {
        assert_eq!(piece.end.y, 0.0);
        assert!(
            !over_a_deck(&config.ship, piece.end),
            "never comes down on a deck"
        );
    }
}

#[test]
fn a_lurch_slides_gear_only_on_dry_standing_decks() {
    let (config, schedule) = sim("steamer", "42");
    let layout = &config.ship;
    let mut collapsed = -1;
    let mut tick = Ticks::RATE;
    while tick <= schedule.end_tick() && collapsed < 0 {
        let pose = schedule.pose_at(tick);
        if pose.collapsed.iter().any(|name| name == "bridge") && whole(&pose) {
            collapsed = tick;
        }

        tick += Ticks::RATE;
    }

    assert!(collapsed > 0, "her bridge gives way");
    let planner = CollapsePlanner::new(Arc::clone(layout), Arc::clone(&schedule));
    let mut cues = Vec::new();
    let mut lurched = event(EventKind::ShipLurched, collapsed);
    lurched.heel_deg = 15.0;
    planner.plan(collapsed - 1, collapsed, &[lurched], None, &mut cues);
    let slides = of(&cues, Kind::Slide);
    assert!(!slides.is_empty(), "loose gear sliding");
    let now = schedule.pose_at(collapsed);
    for slide in &slides {
        assert_eq!(slide.toward.z, 1.0, "a starboard lurch puts starboard down");
        assert!(slide.end.x * slide.end.z > 0.0, "across its deck");
        let dry = [(1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)]
            .iter()
            .any(|(x, z)| {
                now.world_height(slide.position + Vec3::new(slide.end.x * x, 0.0, slide.end.z * z))
                    > collapse_planner::SLIDE_DRY
            });
        assert!(dry, "out of the sea");
    }

    for platform in &layout.platforms {
        let middle = platform.area.get_center();
        let slid = slides
            .iter()
            .any(|slide| slide.position == Vec3::new(middle.x, platform.height, middle.y));
        if platform.name == "bridge" {
            assert!(!slid, "nothing slides on a deck that has given way");
        }

        let (low, high) = (platform.area.position, platform.area.end());
        let under = [
            (high.x, high.y),
            (low.x, low.y),
            (high.x, low.y),
            (low.x, high.y),
        ]
        .iter()
        .all(|(x, z)| now.world_height(Vec3::new(*x, platform.height, *z)) < 0.0);
        if under {
            assert!(!slid, "{} is under the sea", platform.name);
        }
    }
}

#[test]
fn the_plunge_slides_gear_downhill_and_goes_on_sliding() {
    let (config, schedule) = sim("steamer", "1701");
    let plunge = schedule.plunge_tick();
    assert!(plunge > 0, "she plunges");
    assert!(whole(&schedule.pose_at(plunge + Ticks::RATE * 6)));
    let planner = CollapsePlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let mut first = Vec::new();
    planner.plan(
        plunge - 1,
        plunge,
        &[event(EventKind::PlungeBegan, plunge)],
        None,
        &mut first,
    );
    let slides = of(&first, Kind::Slide);
    assert!(
        !slides.is_empty(),
        "gear sliding down the decks still out of the sea"
    );
    let pose = schedule.pose_at(plunge);
    for slide in &slides {
        assert!(
            pose.world_height(slide.position + slide.toward) < pose.world_height(slide.position),
            "downhill"
        );
    }

    let span = Ticks::RATE * 6;
    let mut slid = HashSet::new();
    for tick in plunge + 1..=plunge + span {
        let mut cues = Vec::new();
        planner.plan(tick - 1, tick, &[], None, &mut cues);
        for slide in of(&cues, Kind::Slide) {
            slid.insert(slide.tick);
        }
    }

    assert_eq!(
        slid.len() as i32,
        span / collapse_planner::SLIDE_TICKS,
        "gear goes on sliding"
    );
}

// --- FailurePlannerTests ---

#[test]
fn a_door_bursting_between_her_rooms_throws_water_into_the_drier_one() {
    let (config, schedule) = sim("freighter", "1656700529");
    let structure = config.ship.structure.clone().unwrap();
    let mut tick = schedule.plunge_tick();
    while tick > 1 && !whole(&schedule.pose_at(tick)) {
        tick -= Ticks::RATE;
    }

    let pose = schedule.pose_at(tick);
    let between = |wet: bool| {
        let failing = schedule.failing();
        let found = failing.iter().find(|opening| {
            let foot = opening.centre - Vec3::UP * (opening.size.y * 0.5);
            let foot = pose.world_height(foot);
            let sides: Vec<i32> = opening
                .joins
                .iter()
                .map(|join| structure.cell_named(join))
                .collect();
            opening.kind != OpeningKind::Burst
                && sides.len() == 2
                && !sides.contains(&-1)
                && sides.iter().any(|&side| pose.levels[side as usize] > foot) == wet
        });
        found.cloned().expect("a door between two of her rooms")
    };
    let inner = between(true);
    let planner = FailurePlanner::new(&config.ship, Arc::clone(&schedule), None);
    let planned = |door: &ShipOpening| {
        let mut cues = Vec::new();
        let mut gave = event(EventKind::OpeningGaveWay, tick);
        gave.cell = door.name.clone();
        planner.plan(tick - 1, tick, &[gave], &mut cues);
        cues
    };
    let by_air = planned(&between(false));
    assert!(of(&by_air, Kind::Spray).is_empty(), "air alone, no water");
    assert_eq!(of(&by_air, Kind::Splinters).len(), 1, "but splinters");
    let cues = planned(&inner);
    let sprays = of(&cues, Kind::Spray);
    assert_eq!(sprays.len(), 1, "one sheet of white water");
    let spray = &sprays[0];
    assert!(
        spray.inside,
        "thrown into one of her rooms: lit by her lamps alone"
    );
    let most = failure_planner::MOST_RISE + 1e-9;
    assert!((failure_planner::LEAST_RISE..=most).contains(&rise(spray)));
    assert!(
        spray.position.distance_to(spray.end) > 0.1,
        "along the opening's foot"
    );

    let pose = schedule.pose_at(tick);
    let a = structure.cell_named(&inner.joins[0]) as usize;
    let b = structure.cell_named(&inner.joins[1]) as usize;
    let into = if pose.levels[a] >= pose.levels[b] {
        b
    } else {
        a
    };
    let room = (structure.cells[into].low + structure.cells[into].high) * 0.5;
    let axis = inner.facing() as usize;
    if axis != 1 {
        assert!(
            spray.toward[axis] * (room[axis] - inner.centre[axis]) > 0.0,
            "toward the room it bursts into"
        );
    }

    assert_eq!(of(&cues, Kind::Splinters).len(), 1, "and splinters off it");
}

#[test]
fn a_funnel_coming_down_raises_dust_and_rains_wreckage() {
    let (config, schedule) = sim("steamer", "1701");
    let planner = FailurePlanner::new(&config.ship, Arc::clone(&schedule), None);
    let mut fall = None;
    let mut tick = 1;
    while tick <= schedule.end_tick() && fall.is_none() {
        let pose = schedule.pose_at(tick);
        fall = pose.falls.first().cloned();
        tick += 30;
    }

    let fall = fall.expect("her funnel falls");
    let lands = fall.lands_at;
    let mut cues = Vec::new();
    planner.plan(lands - 1, lands, &[], &mut cues);
    let clouds = of(&cues, Kind::Cloud);
    assert_eq!(clouds.len(), 1, "a cloud of dust and soot where it lands");
    assert_eq!(clouds[0].radius, failure_planner::LANDING_DUST);
    assert_eq!(of(&cues, Kind::Debris).len(), 1, "wreckage raining round");
    let middle = fall.fitting.base
        + Vec3::new(fall.along.x, 0.0, fall.along.y) * (fall.fitting.height * 0.5);
    assert!(
        clouds[0].position.distance_to(middle) < 1e-9,
        "halfway along the funnel"
    );

    cues.clear();
    planner.plan(lands, lands + 1, &[], &mut cues);
    assert!(of(&cues, Kind::Cloud).is_empty(), "once");

    cues.clear();
    let warned = fall.warned_at;
    let mut straining = event(EventKind::FunnelStraining, warned);
    straining.cell = fall.fitting.name;
    planner.plan(warned - 1, warned, &[straining], &mut cues);
    if !schedule.pose_at(warned).falls.is_empty() {
        assert_eq!(
            of(&cues, Kind::Belch).len(),
            1,
            "straining at its stays, it coughs"
        );
    }
}

// --- SeaPlannerTests ---

#[test]
fn out_of_a_deck_is_across_its_nearest_edge() {
    let area = Rect2::from_xywh(0.0, 0.0, 10.0, 4.0);
    let out = sea_planner::edge_outward;
    assert_eq!(
        out(area, Vec3::new(0.2, 0.0, 2.0)),
        Vec3::new(-1.0, 0.0, 0.0)
    );
    assert_eq!(
        out(area, Vec3::new(9.9, 0.0, 2.0)),
        Vec3::new(1.0, 0.0, 0.0)
    );
    assert_eq!(
        out(area, Vec3::new(5.0, 0.0, 0.1)),
        Vec3::new(0.0, 0.0, -1.0)
    );
    assert_eq!(
        out(area, Vec3::new(5.0, 0.0, 3.9)),
        Vec3::new(0.0, 0.0, 1.0)
    );
}

#[test]
fn the_sea_crosses_her_decks_along_their_waterline() {
    let (config, schedule) = sim("", "1701");
    let mut crossed = 0;
    let mut tick = 0;
    while tick <= schedule.end_tick() && crossed < 20 {
        let pose = schedule.pose_at(tick);
        if !whole(&pose) {
            break;
        }

        for platform in &config.ship.platforms {
            let Some((a, b)) = sea_planner::crossing(platform.area, platform.height, &pose) else {
                continue;
            };
            crossed += 1;
            assert!(
                pose.world_height(a).abs() < 0.02,
                "{} at tick {tick}",
                platform.name
            );
            assert!(
                pose.world_height(b).abs() < 0.02,
                "{} at tick {tick}",
                platform.name
            );
            assert!((a.y - platform.height).abs() < 1e-9, "on the deck");
            assert!(
                platform.area.grow(0.001).has_point(Vec2::new(a.x, a.z)),
                "on its edge"
            );
        }

        tick += 90;
    }

    assert!(crossed > 0, "she settles until the sea crosses her decks");
}

#[test]
fn someone_going_in_splashes() {
    let (config, schedule) = sim("", "1701");
    let mut planner = SeaPlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let mut match_sim = sinking_common::match_sim(&config);
    let before = match_sim.snapshot();
    let after = match_sim.snapshot();
    let tick = after["tick"].as_i32();
    let went = SimEvent::new(EventKind::EnteredWater, tick, 2);
    let mut cues = Vec::new();
    planner.plan(&before, &after, &[went], &mut cues);
    let splash = of(&cues, Kind::Splash).pop().expect("a splash");
    assert_eq!(splash.seat(), 2);
    assert!(splash.on_sea);
    assert_eq!(
        splash.strength,
        sea_planner::SPLASH_LEAST,
        "standing still, the least of a splash"
    );
    assert!(
        (sea_planner::LEAST_SPLASH_RISE..=sea_planner::MOST_SPLASH_RISE).contains(&rise(&splash))
    );
}

#[test]
fn a_landing_kicks_up_dust_and_a_breaking_railing_splinters() {
    let (config, schedule) = sim("", "1701");
    let mut planner = SeaPlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let mut match_sim = sinking_common::match_sim(&config);
    let before = match_sim.snapshot();
    let after = match_sim.snapshot();
    let tick = after["tick"].as_i32();
    let mut landed = SimEvent::new(EventKind::Landed, tick, 3);
    landed.stagger_ticks = 6;
    let mut broke = event(EventKind::RailingBroke, tick);
    broke.railing = 0;
    let mut cues = Vec::new();
    planner.plan(&before, &after, &[landed, broke], &mut cues);
    let dust = of(&cues, Kind::Dust).pop().expect("dust");
    assert_eq!(dust.seat(), 3);
    assert_eq!(dust.strength, 6.0, "as hard as the drop cost");
    assert!(!dust.on_sea);
    let splinters = of(&cues, Kind::Splinters).pop().expect("splinters");
    assert_eq!(
        splinters.position,
        config.ship.railing_middle(0, 0.5),
        "from the middle of the span"
    );
    assert_eq!(
        of(&cues, Kind::Flotsam).len(),
        2,
        "two of its planks thrown onto the sea"
    );
}

#[test]
fn a_railing_broken_inside_her_throws_nothing_overboard() {
    let (config, schedule) = sim("", "1701");
    let mut planner = SeaPlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let snapshot = sinking_common::match_sim(&config).snapshot();
    let inside = (0..config.ship.railings.len() as i32)
        .find(|&railing| !planner.outdoors(config.ship.railing_middle(railing, 0.5)))
        .expect("a railing round a stair below her decks");
    let mut broke = event(EventKind::RailingBroke, snapshot["tick"].as_i32());
    broke.railing = inside;
    let mut cues = Vec::new();
    planner.plan(&snapshot, &snapshot, &[broke], &mut cues);
    assert_eq!(of(&cues, Kind::Splinters).len(), 1);
    assert!(of(&cues, Kind::Flotsam).is_empty());
}

#[test]
fn spray_rains_over_her_all_through_the_plunge() {
    let (config, schedule) = sim("", "1701");
    let mut planner = SeaPlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let plunged = schedule.plunge_tick();
    assert!(plunged > 0, "she plunges");
    let mut cues = Vec::new();
    let mut last: f64 = 0.0;
    let mut rained = 0;
    for tick in plunged - 30..=schedule.end_tick() {
        let before = at_tick(tick - 1);
        let now = at_tick(tick);
        cues.clear();
        planner.plan(&before, &now, &[], &mut cues);
        let rain = of(&cues, Kind::Rain);
        let pose = schedule.pose_at(tick);
        if tick < plunged || planner.sunk(&pose) || !whole(&pose) {
            assert!(
                rain.is_empty(),
                "no spray before the plunge or once she is under, at {tick}"
            );
            continue;
        }

        assert_eq!(rain.len(), 1, "one rain a tick of the plunge, at {tick}");
        assert!((0.25..=1.0).contains(&rain[0].strength));
        assert!(rain[0].strength >= last, "gathering");
        last = rain[0].strength;
        rained += 1;
    }

    assert!(
        rained > Ticks::RATE * sea_planner::RAIN_GATHER as i32,
        "all through her plunge"
    );
    assert_eq!(last, 1.0, "at its worst once it has gathered");
}

#[test]
fn the_spray_thins_as_the_eye_stands_higher_over_the_sea() {
    use drawing::sinking_fx::{rain_reach, RAIN_HIGH, RAIN_LOW};
    // None on her stern stood up out of the plunge.
    assert_eq!(rain_reach(-2.0), 1.0);
    assert_eq!(rain_reach(RAIN_LOW), 1.0);
    assert_eq!(rain_reach(RAIN_HIGH), 0.0);
    assert_eq!(rain_reach(30.0), 0.0);
    let mut last = 1.0;
    for step in 0..=120 {
        let reach = rain_reach(RAIN_LOW + (RAIN_HIGH - RAIN_LOW) * step as f32 / 120.0);
        assert!(reach <= last && last - reach < 0.02, "{last} to {reach}");
        last = reach;
    }
    assert_eq!(last, 0.0);
}

#[test]
fn her_sinking_washes_her_decks_and_throws_spray() {
    let (config, schedule) = sim("", "1701");
    let mut planner = SeaPlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let (mut washes, mut sprays, mut sheets, mut boils, mut wrecks) = (0, 0, 0, 0, 0);
    let mut cues = Vec::new();
    let mut before = at_tick(0);
    for tick in 1..=schedule.end_tick() {
        if !whole(&schedule.pose_at(tick)) {
            break;
        }

        let now = at_tick(tick);
        cues.clear();
        planner.plan(&before, &now, &[], &mut cues);
        for cue in &cues {
            washes += (cue.what == Kind::Wash) as i32;
            sprays += (cue.what == Kind::Spray) as i32;
            sheets += (cue.what == Kind::Spray && cue.end != cue.position) as i32;
            boils += (cue.what == Kind::Bubbles && cue.radius > 5.0) as i32;
            wrecks += (cue.what == Kind::Flotsam) as i32;
            if cue.what == Kind::Flotsam || cue.what == Kind::Rain {
                continue;
            }

            assert!(
                (sea_planner::WASH_LEAST..=1.0).contains(&cue.strength),
                "{}",
                cue.describe()
            );
        }

        before = now;
    }

    assert!(washes > 0, "the sea crossing her decks");
    assert!(sprays > 0, "and bursting at their edges");
    assert!(
        sheets > 0,
        "slapped up her side as she lurches, breaking over it in the plunge"
    );
    assert_eq!(boils, 1, "and boiling once where she went down");
    assert!(
        wrecks >= sea_planner::WRECKAGE,
        "leaving her wreckage on the sea"
    );
}

/// The point of the sea straight under or over one of hers, in her space.
fn on_the_sea(pose: &ShipPose, point: Vec3) -> Vec3 {
    let basis = pose.transform.basis;
    let sky = Vec3::new(basis.x().y, basis.y().y, basis.z().y);
    point - sky * pose.world_height(point)
}

#[test]
fn the_seas_sheets_rise_outside_her_rooms_however_she_lies() {
    for (ship, seed) in [
        ("ferry", "13"),
        ("trawler", "7"),
        ("barque", "21"),
        ("steamer", "5"),
    ] {
        let (config, schedule) = sim(ship, seed);
        let structure = config.ship.structure.as_ref().expect("her structure");
        let cells = CellMap::new(Arc::clone(structure));
        let mut planner = SeaPlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
        let (mut sheets, mut most_heel) = (0, 0.0f64);
        for tick in (0..=schedule.end_tick()).step_by(5) {
            let pose = schedule.pose_at(tick);
            if !whole(&pose) {
                break;
            }
            let mut lurch = event(EventKind::ShipLurched, tick);
            lurch.heel_deg = pose.heel_deg;
            let mut cues = Vec::new();
            planner.plan(&at_tick(tick - 1), &at_tick(tick), &[lurch], &mut cues);
            for cue in of(&cues, Kind::Spray) {
                if cue.end == cue.position {
                    continue;
                }
                sheets += 1;
                most_heel = most_heel.max(pose.heel_deg.abs());
                for share in [0.0, 0.25, 0.5, 0.75, 1.0] {
                    let at = on_the_sea(&pose, cue.position.lerp(cue.end, share));
                    assert!(
                        !covered(Some(&cells), at),
                        "{ship} at {tick}, heeled {:.0}, trimmed {:.0}: in her at {at:?}",
                        pose.heel_deg,
                        pose.trim_deg
                    );
                }
            }
        }
        assert!(sheets > 0, "{ship} throws none");
        assert!(most_heel > 10.0, "{ship} heels {most_heel} at most");
    }
}

#[test]
fn what_boils_up_astern_comes_out_of_the_sea_and_what_breaks_off_her_is_thrown() {
    let (config, schedule) = sim("tug", "12");
    let mut planner = SeaPlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let plunge = schedule.plunge_tick();
    assert!(plunge > 0);
    let mut cues = Vec::new();
    for tick in plunge..=schedule.end_tick() {
        planner.plan(&at_tick(tick - 1), &at_tick(tick), &[], &mut cues);
    }
    let pieces = of(&cues, Kind::Flotsam);
    assert!(pieces.len() > sea_planner::WRECKAGE as usize);
    for piece in pieces {
        assert!(
            matches!(piece.what, What::Flotsam { risen: true, .. }),
            "{}",
            piece.describe()
        );
    }

    let mut thrown = Vec::new();
    let from = Vec3::new(0.0, 2.0, 0.0);
    let out = Vec3::new(0.0, 0.0, 1.0);
    planner.throw(Piece::Crate, from, out, plunge, &mut thrown);
    assert!(matches!(thrown[0].what, What::Flotsam { risen: false, .. }));
}

// --- FxPiecesTests ---

fn parted() -> (Arc<sim::match_config::MatchConfig>, Arc<SinkSchedule>) {
    sim("freighter", "1656700529")
}

fn parted_tick(schedule: &SinkSchedule) -> i32 {
    let mut tick = schedule.hit_tick();
    while tick <= schedule.end_tick() {
        if schedule.pose_at(tick).standing.len() > 1 {
            for back in (tick - Ticks::RATE + 1..=tick).rev() {
                if schedule.pose_at(back - 1).standing.len() < 2 {
                    return back;
                }
            }

            return tick;
        }

        tick += Ticks::RATE;
    }

    -1
}

#[test]
fn while_she_is_whole_everything_is_on_the_whole_ship() {
    let (_, schedule) = parted();
    let pose = schedule.pose_at(schedule.hit_tick() + 1);
    assert!(whole(&pose));
    for x in [-80.0, 0.0, 15.7, 80.0] {
        assert!(Arc::ptr_eq(
            &fx_pieces::at(&schedule, &pose, Vec3::new(x, 0.0, 0.0)),
            &pose
        ));
    }

    let splash = What::Splash { seat: 2, rise: 0.0 };
    let mut cue = FxCue::new(splash, 1, Vec3::new(70.0, 0.0, 0.0));
    cue.on = 1;
    assert_eq!(
        fx_pieces::of(&cue, &pose, &schedule, None),
        0,
        "whatever a cue says"
    );
}

#[test]
fn once_she_has_parted_each_point_is_on_the_piece_it_lies_along() {
    let (_, schedule) = parted();
    let parted = parted_tick(&schedule);
    assert!(parted > 0, "her seed parts her");
    let pose = schedule.pose_at(parted + Ticks::RATE);
    assert!(!whole(&pose));
    let standing = &pose.standing;
    let aft = standing[0];
    let fore = *standing.last().unwrap();
    let cut = schedule.span_of(fore).x;
    let along = |x| fx_pieces::along(standing, &schedule, x);
    assert_eq!(along(-85.0), aft, "her stern");
    assert_eq!(along(80.0), fore, "her bow");
    assert_eq!(along(cut - 0.01), aft, "aft of the cut");
    assert_eq!(along(cut), fore, "at it");
    assert_eq!(along(-1000.0), aft);
    assert_eq!(along(1000.0), fore);

    let at_stern = fx_pieces::at(&schedule, &pose, Vec3::new(-60.0, 0.0, 0.0));
    let at_bow = fx_pieces::at(&schedule, &pose, Vec3::new(60.0, 0.0, 0.0));
    assert!(Arc::ptr_eq(&at_stern, &pose.of_piece(aft)));
    assert!(Arc::ptr_eq(&at_bow, &pose.of_piece(fore)));
    assert_ne!(
        at_stern.transform.basis, at_bow.transform.basis,
        "the two stand apart"
    );

    let first = fx_pieces::stretch(standing, &schedule, 0);
    let last = fx_pieces::stretch(standing, &schedule, standing.len() - 1);
    assert!(first.x == f64::NEG_INFINITY && last.y == f64::INFINITY);
    assert_eq!(first.y, fx_pieces::stretch(standing, &schedule, 1).x);
}

#[test]
fn a_cue_plays_on_the_piece_it_names_its_seats_or_its_points() {
    let (_, schedule) = parted();
    let pose = schedule.pose_at(parted_tick(&schedule) + Ticks::RATE);
    let aft = pose.standing[0];
    let fore = *pose.standing.last().unwrap();
    let seat = |seat: i32, piece: i32| {
        let mut entry = sim::snapshot_field::Snapshot::new();
        entry.insert("seat".into(), SnapValue::Int(seat));
        entry.insert("piece".into(), SnapValue::Int(piece));
        Arc::new(entry)
    };
    let seats = vec![seat(0, aft), seat(1, fore)];
    let bow = FxCue::new(What::Spray { rise: 0.0 }, 1, Vec3::new(70.0, 0.0, 0.0));
    assert_eq!(
        fx_pieces::of(&bow, &pose, &schedule, Some(&seats)),
        fore,
        "by its point"
    );
    let splash = FxCue::new(
        What::Splash { seat: 0, rise: 0.0 },
        1,
        Vec3::new(70.0, 0.0, 0.0),
    );
    assert_eq!(
        fx_pieces::of(&splash, &pose, &schedule, Some(&seats)),
        aft,
        "by its seat's piece"
    );
    let thrown = What::Splash { seat: 0, rise: 0.0 };
    let mut named = FxCue::new(thrown, 1, Vec3::new(-70.0, 0.0, 0.0));
    named.on = fore;
    assert_eq!(
        fx_pieces::of(&named, &pose, &schedule, Some(&seats)),
        fore,
        "by the piece it names"
    );
}

#[test]
fn an_area_is_cut_to_a_stretch() {
    let deck = Rect2::from_xywh(-66.0, -10.4, 140.0, 20.8);
    let aft = fx_pieces::cut(deck, Vec2::new(f64::NEG_INFINITY, 15.7)).unwrap();
    assert_eq!(aft.position.x, -66.0);
    assert!((aft.size.x - 81.7).abs() < 1e-4);
    assert!((aft.size.y - 20.8).abs() < 1e-4);
    let fore = fx_pieces::cut(deck, Vec2::new(15.7, f64::INFINITY)).unwrap();
    assert!((fore.position.x + fore.size.x - 74.0).abs() < 1e-4);
    assert!(
        fx_pieces::cut(deck, Vec2::new(80.0, f64::INFINITY)).is_none(),
        "none of it there"
    );
}

#[test]
fn the_sea_crosses_each_pieces_decks_as_it_stands() {
    let (config, schedule) = parted();
    let parted = parted_tick(&schedule);
    let mut planner = SeaPlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let mut cues = Vec::new();
    let mut washed = 0;
    let mut tick = parted + 1;
    while tick <= schedule.end_tick() && tick < parted + Ticks::RATE * 120 {
        cues.clear();
        planner.plan(&at_tick(tick - 1), &at_tick(tick), &[], &mut cues);
        let pose = schedule.pose_at(tick);
        for cue in of(&cues, Kind::Wash) {
            washed += 1;
            let place = pose.standing.iter().position(|p| *p == cue.on);
            let place = place.unwrap_or_else(|| panic!("on a piece standing at tick {tick}"));
            let piece = pose.of_piece(cue.on);
            assert!(
                piece.world_height(cue.position).abs() < 0.02,
                "at the sea as its piece stands"
            );
            assert!(piece.world_height(cue.end).abs() < 0.02);
            let stretch = fx_pieces::stretch(&pose.standing, &schedule, place);
            assert!(
                cue.position.x >= stretch.x - 1e-9 && cue.position.x <= stretch.y + 1e-9,
                "along its own stretch"
            );
        }

        tick += 1;
    }

    assert!(washed > 0, "the sea washes over her pieces' decks");
}

#[test]
fn a_loose_thing_is_on_the_piece_its_point_lies_along() {
    let (_, schedule) = parted();
    let pose = schedule.pose_at(parted_tick(&schedule) + Ticks::RATE);
    let cut = schedule.span_of(*pose.standing.last().unwrap()).x;
    let mut x = cut - 3.0;
    while x <= cut + 3.0 {
        let piece = fx_pieces::along(&pose.standing, &schedule, x);
        assert!(pose.standing.contains(&piece), "a piece standing at x {x}");
        x += 0.25;
    }
}

#[test]
fn gear_slides_down_each_pieces_decks_as_it_stands() {
    let (config, schedule) = parted();
    let tick = parted_tick(&schedule) + Ticks::RATE;
    let pose = schedule.pose_at(tick);
    assert!(!whole(&pose));
    let planner = CollapsePlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    for kind in [EventKind::ShipLurched, EventKind::PlungeBegan] {
        let mut cues = Vec::new();
        let mut told = event(kind, tick);
        told.heel_deg = 15.0;
        planner.plan(tick - 1, tick, &[told], None, &mut cues);
        let slides = of(&cues, Kind::Slide);
        assert!(
            !slides.is_empty(),
            "{kind:?}: loose gear slides on her pieces"
        );
        for slide in slides {
            let place = pose
                .standing
                .iter()
                .position(|p| *p == slide.on)
                .expect("a piece standing");
            let stretch = fx_pieces::stretch(&pose.standing, &schedule, place);
            assert!(slide.position.x - slide.end.x >= stretch.x - 1e-9);
            assert!(slide.position.x + slide.end.x <= stretch.y + 1e-9);
            let piece = pose.of_piece(slide.on);
            let highest = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
                .iter()
                .map(|(x, z)| {
                    piece.world_height(
                        slide.position + Vec3::new(slide.end.x * x, 0.0, slide.end.z * z),
                    )
                })
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(
                highest >= collapse_planner::SLIDE_DRY,
                "out of the sea as its piece stands"
            );
            if kind == EventKind::PlungeBegan {
                let downhill = collapse_planner::downhill(&piece);
                assert!(
                    (slide.toward - downhill).length() < 1e-9,
                    "down its own piece's slope"
                );
            } else {
                assert_eq!(slide.toward.z, 1.0, "a starboard lurch puts starboard down");
            }
        }
    }
}

#[test]
fn a_deck_gives_way_on_her_pieces() {
    let (config, schedule) = parted();
    let tick = parted_tick(&schedule) + Ticks::RATE;
    assert!(!whole(&schedule.pose_at(tick)));
    let planner = CollapsePlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let deck = config.ship.platforms.last().unwrap().name.clone();
    let mut cues = Vec::new();
    let mut told = event(EventKind::PlatformCollapsed, tick);
    told.platform = deck.clone();
    planner.plan(tick - 1, tick, &[told], None, &mut cues);
    for kind in [Kind::Cloud, Kind::Splinters, Kind::Chunks, Kind::Planks] {
        assert!(!of(&cues, kind).is_empty(), "{kind:?} from {deck}");
    }
}

#[test]
fn the_sea_comes_in_through_the_gash_on_each_piece() {
    let (config, schedule) = parted();
    let layout = &config.ship;
    let parted = parted_tick(&schedule);
    let pose = schedule.pose_at(parted + Ticks::RATE);
    let damage = schedule.damage().unwrap();
    for opening in &damage.openings {
        let piece = fx_pieces::along(&pose.standing, &schedule, opening.centre.x);
        let cells = schedule.structure_of(piece);
        assert_eq!(pose.of_piece(piece).levels.len(), cells.cells.len());
        assert!(
            cells.cell_named(&opening.joins[0]) >= 0,
            "the room it opens is on its piece"
        );
    }

    let mut planner = GashPlanner::new(
        Arc::clone(&schedule),
        layout.structure.clone(),
        Some(layout),
        10.0,
    );
    let mut cues = Vec::new();
    let hit = schedule.hit_tick();
    planner.breach(hit, hit + 1, &schedule.pose_at(hit + 1), &mut cues);
    let mut tick = parted + 1;
    while tick <= schedule.end_tick() && tick < parted + Ticks::RATE * 60 {
        cues.clear();
        let now = schedule.pose_at(tick);
        planner.breach(tick - 1, tick, &now, &mut cues);
        for cue in &cues {
            if cue.what == Kind::Jet || cue.what == Kind::Boil {
                let opening = &damage.openings[source(cue)];
                assert_eq!(
                    cue.on,
                    fx_pieces::along(&now.standing, &schedule, opening.centre.x),
                    "on the piece its stretch lies along"
                );
            }
        }

        tick += 1;
    }
}

// --- GashTests (the planner's) ---

fn default_gash(
    lined: bool,
) -> (
    Arc<sim::match_config::MatchConfig>,
    Arc<SinkSchedule>,
    GashPlanner,
) {
    let (config, schedule) = sim("", "1701");
    let planner = GashPlanner::new(
        Arc::clone(&schedule),
        config.ship.structure.clone(),
        lined.then_some(&*config.ship),
        10.0,
    );
    (config, schedule, planner)
}

#[test]
fn a_gash_looks_as_big_as_the_sea_it_lets_in() {
    assert_eq!(gash::size(0.001), 0.0, "a scrape");
    assert_eq!(gash::size(gash::LEAST_AREA), 0.0);
    assert!((gash::size(gash::MOST_AREA) - 1.0).abs() < 1e-12);
    assert_eq!(gash::size(100.0), 1.0, "the most there is");
    assert!((gash::size((gash::LEAST_AREA * gash::MOST_AREA).sqrt()) - 0.5).abs() < 1e-9);
}

#[test]
fn along_a_line_is_by_its_length() {
    let line = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(1.0, 3.0, 0.0),
    ];
    assert_eq!(gash::length(&line), 4.0);
    assert_eq!(gash::along(&line, 0.5), Vec3::new(1.0, 1.0, 0.0));
    assert_eq!(gash::along(&line, 1.0), Vec3::new(1.0, 3.0, 0.0));
}

#[test]
fn the_strike_throws_white_water_along_her_waterline() {
    let (config, schedule, mut planner) = default_gash(false);
    assert!(schedule.damage().is_some(), "the default match is struck");
    let mut cues = Vec::new();
    planner.strike(schedule.hit_tick(), &mut cues);
    let sheets = of(&cues, Kind::Strike);
    assert!((1..=gash::STRIKES as usize).contains(&sheets.len()));
    assert!((1..=gash::MISTS as usize).contains(&of(&cues, Kind::Mist).len()));
    assert!((1..=gash::FROTHS as usize).contains(&of(&cues, Kind::Froth).len()));
    let side = schedule.hit().unwrap().side as f64;
    for sheet in &sheets {
        assert!(
            (gash::LEAST_RISE * gash::DEEP_SHARE * 0.85..=gash::MOST_RISE).contains(&rise(sheet)),
            "{}",
            sheet.describe()
        );
        assert!((0.0..=1.0).contains(&sheet.strength));
        assert_eq!(
            SimMath::sign(sheet.position.z),
            side,
            "on the side she is struck"
        );
        assert!(sheet.toward.y > 0.8, "thrown up");
    }

    for froth in of(&cues, Kind::Froth) {
        assert!(froth.on_sea);
        assert_eq!(
            froth.position.y,
            config.ship.structure.as_ref().unwrap().waterline_y
        );
    }
}

#[test]
fn bursts_come_up_every_few_ticks_dying_down() {
    let (_, schedule, mut planner) = default_gash(false);
    let mut cues = Vec::new();
    let struck = schedule.hit_tick();
    planner.bursts(struck + gash::GASH_TICKS, &mut cues);
    assert!(cues.is_empty(), "none before the strike");

    planner.strike(struck, &mut cues);
    cues.clear();
    let mut last = f64::MAX;
    let end = Ticks::from_seconds(gash::GASH_SECONDS);
    for since in 1..=end {
        planner.bursts(struck + since, &mut cues);
    }

    assert!(
        (cues.len() as i32 - end / gash::GASH_TICKS).abs() <= 1,
        "one every GASH_TICKS"
    );
    for burst in &cues {
        assert_eq!(burst.what, Kind::Spurt);
        assert_eq!((burst.tick - struck) % gash::GASH_TICKS, 0);
        assert!(burst.strength <= last + 1e-9, "dying down");
        last = burst.strength;
    }

    cues.clear();
    planner.bursts(struck + end + 1, &mut cues);
    planner.bursts(struck + end + gash::GASH_TICKS, &mut cues);
    assert!(cues.is_empty(), "and done");
}

#[test]
fn a_hull_that_can_break_is_whole_till_it_parts() {
    let (_, schedule) = parted();
    assert!(
        schedule.pose_at(1).pieces.len() > 1,
        "a hull that can break lists its pieces"
    );
    assert!(whole(&schedule.pose_at(1)), "whole all the same");
    assert!(
        whole(&schedule.pose_at(schedule.hit_tick() + 1)),
        "and once she is holed"
    );
    assert!(
        !whole(&schedule.pose_at(schedule.end_tick())),
        "till she parts"
    );
    let (_, default) = sim("", "1701");
    assert!(
        whole(&default.pose_at(1)),
        "a hull that never breaks is whole"
    );
}

#[test]
fn the_sea_jets_in_through_the_gash_then_boils_up() {
    let (config, schedule, mut planner) = default_gash(true);
    let struck = schedule.hit_tick();
    let (mut first_jet, mut last_jet, mut boils) = (-1, -1, 0);
    let mut cues = Vec::new();
    let damage = schedule.damage().unwrap();
    for tick in struck + 1..=schedule.end_tick() {
        let pose = schedule.pose_at(tick);
        if !whole(&pose) {
            break;
        }

        cues.clear();
        planner.breach(tick - 1, tick, &pose, &mut cues);
        for cue in &cues {
            assert!((0.0..=1.0).contains(&cue.strength), "{}", cue.describe());
            if cue.what == Kind::Jet || cue.what == Kind::Boil {
                let opened = config.ship.opened_place(&damage.openings[source(cue)]);
                for y in [cue.position.y, cue.end.y] {
                    assert!(
                        y >= opened.x - 1e-9 && y <= opened.y + 1e-9,
                        "inside the room it opens: {}",
                        cue.describe()
                    );
                }
            }

            if cue.what == Kind::Jet {
                first_jet = if first_jet < 0 { tick } else { first_jet };
                last_jet = tick;
                assert!(rise(cue) >= gash::JET_LEAST, "thrown across the room");
                assert!((gash::LEAST_JET..=gash::MOST_JET).contains(&cue.radius));
                assert_eq!(
                    cue.toward.z,
                    -(schedule.hit().unwrap().side as f64),
                    "inboard"
                );
            }

            boils += (cue.what == Kind::Boil) as i32;
        }
    }

    assert!(
        (struck + 1..=struck + gash::BREACH_TICKS).contains(&first_jet),
        "the sea jets in as she is struck"
    );
    assert!(
        boils > 0,
        "and boils up once the rooms have filled toward it"
    );
    assert!(last_jet > first_jet, "jetting a while first");
}

#[test]
fn the_gash_tears_rents_in_her_plating_once() {
    let (_, schedule, mut planner) = default_gash(true);
    let struck = schedule.hit_tick();
    let side = schedule.hit().unwrap().side as f64;
    let mut cues = Vec::new();
    planner.breach(struck, struck + 1, &schedule.pose_at(struck + 1), &mut cues);
    let rents = of(&cues, Kind::Rent);
    assert!(
        rents.iter().any(|cue| cue.inside),
        "on the lining of a room the gash opens"
    );
    assert!(rents.iter().any(|cue| !cue.inside), "and on her hull");
    let shell = schedule.damage().unwrap().openings[0].centre.z;
    for rent in &rents {
        assert!(
            rent.radius >= gash::RENT_LEAST * 0.5 - 1e-12,
            "{}",
            rent.describe()
        );
        assert!(rent.position.distance_to(rent.end) > 0.0, "along the gash");
        assert_eq!(
            rent.toward.z,
            if rent.inside { -side } else { side },
            "{}",
            rent.describe()
        );
        assert_eq!(rent.tick, struck, "torn as she is struck");
        if rent.inside {
            assert!(
                side * rent.position.z < side * shell,
                "inboard of her shell"
            );
        }
    }

    cues.clear();
    planner.breach(
        struck + 1,
        struck + 2,
        &schedule.pose_at(struck + 2),
        &mut cues,
    );
    assert!(of(&cues, Kind::Rent).is_empty(), "once");

    planner.reset();
    cues.clear();
    planner.breach(
        struck + 1,
        struck + 2,
        &schedule.pose_at(struck + 2),
        &mut cues,
    );
    assert_eq!(
        of(&cues, Kind::Rent).len(),
        rents.len(),
        "torn again after a replay is sought"
    );
}

#[test]
fn a_seat_slammed_into_her_raises_dust_as_a_landing_does() {
    let (config, schedule) = sim("", "1701");
    let mut planner = SeaPlanner::new(Arc::clone(&config.ship), Arc::clone(&schedule));
    let mut match_sim = sinking_common::match_sim(&config);
    let before = match_sim.snapshot();
    let after = match_sim.snapshot();
    let mut slammed = SimEvent::new(EventKind::Slammed, after["tick"].as_i32(), 2);
    slammed.stagger_ticks = 9;
    let mut cues = Vec::new();
    planner.plan(&before, &after, &[slammed], &mut cues);
    let dust = of(&cues, Kind::Dust).pop().expect("dust");
    assert_eq!(dust.seat(), 2);
    assert_eq!(dust.strength, 9.0);
}
