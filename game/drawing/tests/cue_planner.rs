use crate::sinking_common;

use drawing::cue_planner::CuePlanner;
use drawing::fx_pieces;
use drawing::sinking_fx::whole;
use drawing::sound_cue::{CueKind, SoundCue};
use sim::match_args::RunMatch;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::ship_pose::ShipPose;
use sim::sim_event::EventKind;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

fn snapshot(tick: i32) -> Snapshot {
    let mut snapshot = sinking_common::at_tick(tick);
    snapshot.insert("phase".into(), SnapValue::Int(MatchPhase::Live as i32));
    snapshot
}

fn heard(
    config: &MatchConfig,
    schedule: &Arc<SinkSchedule>,
    from: i32,
    to: i32,
) -> Vec<(SoundCue, Arc<ShipPose>)> {
    let mut planner = CuePlanner::new(
        config,
        config.ship.platforms.len() as i32,
        Arc::clone(schedule),
        -1,
    );
    let mut heard = Vec::new();
    let mut before = snapshot(from);
    for tick in from + 1..=to {
        let now = snapshot(tick);
        let events = schedule.events_at(tick);
        let pose = schedule.pose_at(tick);
        for cue in planner.plan(&before, &now, &events) {
            heard.push((cue, Arc::clone(&pose)));
        }

        before = now;
    }

    heard
}

fn first_tick(schedule: &SinkSchedule, kind: EventKind) -> i32 {
    for tick in schedule.hit_tick()..=schedule.end_tick() {
        if schedule.events_at(tick).iter().any(|e| e.kind == kind) {
            return tick;
        }
    }

    -1
}

fn told(heard: &[(SoundCue, Arc<ShipPose>)]) -> String {
    heard
        .iter()
        .map(|(cue, _)| cue.describe())
        .collect::<Vec<_>>()
        .join("; ")
}

#[test]
fn her_hull_is_heard_breaking_where_she_breaks() {
    let (config, schedule) = sinking_common::sim("freighter", "1656700529");
    let hinging = first_tick(&schedule, EventKind::HullHinging);
    let parted = first_tick(&schedule, EventKind::HullParted);
    assert!(hinging > 0, "her seed hinges her");
    assert!(parted > hinging, "and parts her");
    let after = schedule.pose_at(parted + Ticks::RATE);
    let fore = *after.standing.last().unwrap();
    let cut = schedule.span_of(fore).x;

    let at_hinge = heard(&config, &schedule, hinging - 1, hinging);
    assert!(
        at_hinge
            .iter()
            .any(|(cue, _)| cue.kind == CueKind::Groan && cue.heavy && cue.position.x == cut),
        "a heavy groan from under the hinge: {}",
        told(&at_hinge)
    );

    let at_part = heard(&config, &schedule, parted - 1, parted);
    let tearing = at_part
        .iter()
        .find(|(cue, _)| cue.kind == CueKind::Collapse)
        .map(|(cue, _)| cue.clone())
        .unwrap_or_else(|| panic!("her parting tears: {}", told(&at_part)));
    assert_eq!(tearing.position.x, cut, "where she parts");
    assert_eq!(tearing.gain, 1.0, "at full");
    let groan = at_part
        .iter()
        .find(|(cue, _)| cue.kind == CueKind::Groan)
        .map(|(cue, _)| cue.clone())
        .expect("a groan");
    assert!(
        tearing.position.y > groan.position.y,
        "the tearing through her decks, the groan from her keel"
    );
    assert!(
        at_part
            .iter()
            .any(|(cue, _)| cue.kind == CueKind::Groan && cue.heavy && cue.position.x == cut),
        "and a heavy groan under it"
    );
}

#[test]
fn once_she_has_parted_every_cue_is_on_the_piece_it_happens_on() {
    let (config, schedule) = sinking_common::sim("freighter", "1656700529");
    let parted = first_tick(&schedule, EventKind::HullParted);
    let end = schedule.end_tick().min(parted + 240 * Ticks::RATE);
    let heard_all = heard(&config, &schedule, parted - Ticks::RATE, end);
    let mut broken: BTreeMap<String, i32> = BTreeMap::new();
    let mut pieces = HashSet::new();
    for (cue, pose) in &heard_all {
        if whole(pose) {
            assert_eq!(
                cue.piece,
                0,
                "while she is whole, on the whole ship: {}",
                cue.describe()
            );
            continue;
        }

        assert!(
            pose.standing.contains(&cue.piece),
            "on a piece of her standing: {}",
            cue.describe()
        );
        if cue.kind != CueKind::Creak && cue.kind != CueKind::Groan {
            assert_eq!(
                cue.piece,
                fx_pieces::along(&pose.standing, &schedule, cue.position.x),
                "the one its point lies along: {}",
                cue.describe()
            );
        }

        *broken.entry(format!("{:?}", cue.kind)).or_default() += 1;
        pieces.insert(cue.piece);
    }

    let told = format!("{broken:?}");
    assert!(
        broken.contains_key("Flood"),
        "her pieces' water is heard: {told}"
    );
    assert!(
        broken.contains_key("Groan") || broken.contains_key("Creak"),
        "her pieces strain: {told}"
    );
    assert!(
        pieces.len() > 1,
        "from more than one piece of her: {pieces:?}"
    );
}

#[test]
fn an_open_deck_is_heard_as_the_sea_crosses_it() {
    let (config, schedule) = sinking_common::sim_on("trawler", "7", true);
    let layout = &config.ship;
    let map = CellMap::new(Arc::clone(layout.structure.as_ref().unwrap()));
    let mut open_decks: Vec<(Vec3, usize)> = Vec::new();
    for (platform, deck) in layout.platforms.iter().enumerate() {
        let middle = deck.area.get_center();
        let at = Vec3::new(middle.x, deck.height, middle.y);
        if map.cell_at(Vec3::new(middle.x, deck.height + CellMap::DRY, middle.y)) == CellMap::NONE {
            open_decks.push((at, platform));
        }
    }

    assert!(!open_decks.is_empty(), "the trawler has open decks");
    let end = if schedule.gone_tick() > 0 {
        schedule.gone_tick()
    } else {
        schedule.end_tick()
    };
    let heard_all = heard(&config, &schedule, schedule.hit_tick(), end);
    let sim = MatchSim::create(&config);
    let surfaces = sim.surfaces.borrow();
    let mut floods: BTreeMap<usize, i32> = BTreeMap::new();
    for (cue, pose) in &heard_all {
        if cue.kind != CueKind::Flood {
            continue;
        }

        if let Some(&(_, platform)) = open_decks.iter().find(|(at, _)| *at == cue.position) {
            *floods.entry(platform).or_default() += 1;
            assert!(
                surfaces.flooded(platform as i32, pose),
                "heard as the sea stands over its middle: {}",
                layout.platforms[platform].name
            );
        }
    }

    assert!(!floods.is_empty(), "an open deck is heard going under");
    for (platform, count) in floods {
        assert!(
            count <= 2,
            "once as it comes, not on every wave over it: {}",
            layout.platforms[platform].name
        );
    }
}

#[test]
fn a_played_match_is_heard() {
    let (config, _) = sinking_common::sim_on("trawler", "7", true);
    let mut runner = RunMatch::bots_only(&config);
    let schedule = Arc::clone(&runner.sim.schedule);
    let platforms = runner.sim.surfaces.borrow().platform_count();
    let mut planner = CuePlanner::new(&config, platforms, schedule, -1);
    let mut heard: BTreeMap<String, i32> = BTreeMap::new();
    let mut splashes = 0;
    let mut entered = 0;
    while !runner.is_over() && runner.tick() < 120 * Ticks::RATE {
        let before = Arc::clone(&runner.snapshot);
        let events = runner.step();
        entered += events
            .iter()
            .filter(|e| e.kind == EventKind::EnteredWater)
            .count();
        for cue in planner.plan(&before, &runner.snapshot, &events) {
            *heard.entry(format!("{:?}", cue.kind)).or_default() += 1;
            if cue.kind == CueKind::Splash && cue.seat >= 0 && cue.gain == 1.0 {
                splashes += 1;
            }

            assert!(
                cue.positional,
                "with no seat listening, every sound of the world is from a place: {}",
                cue.describe()
            );
        }
    }

    let told = format!("{heard:?}");
    assert!(heard.contains_key("Footstep"), "bots walk: {told}");
    assert!(heard.contains_key("Grunt"), "bots shove: {told}");
    assert!(
        heard.contains_key("Creak"),
        "she strains as she sinks: {told}"
    );
    assert!(heard.contains_key("Holed"), "the iceberg is heard: {told}");
    assert!(
        splashes >= entered,
        "each going into the sea splashes: {told}"
    );
}

#[test]
fn a_pane_giving_way_is_heard_as_glass_and_her_lights_failing_as_her_dynamos() {
    let (config, schedule) = sinking_common::sim("freighter", "1656700529");
    let all = heard(
        &config,
        &schedule,
        schedule.hit_tick() - 1,
        schedule.end_tick(),
    );
    let count = |kind: CueKind| all.iter().filter(|(cue, _)| cue.kind == kind).count();
    let mut panes = 0;
    let mut others = 0;
    let mut lost = 0;
    for tick in schedule.hit_tick()..=schedule.end_tick() {
        for event in schedule.events_at(tick) {
            match event.kind {
                EventKind::OpeningGaveWay => {
                    let named = |o: &&sim::sinking::ship_opening::ShipOpening| o.name == event.cell;
                    let opening = schedule.failing().iter().find(named);
                    if opening.is_some_and(drawing::broken_glass::breaks) {
                        panes += 1;
                    } else {
                        others += 1;
                    }
                }
                EventKind::PowerLost | EventKind::LightsOut => lost += 1,
                _ => {}
            }
        }
    }
    assert_eq!(count(CueKind::Glass), panes);
    assert_eq!(count(CueKind::Crack), others);
    assert_eq!(count(CueKind::PowerDown), lost);
    assert!(panes > 0 && lost > 0, "this sinking has both");
}

#[test]
fn a_room_is_heard_straining_harder_and_harder_then_bursting() {
    let (config, schedule) = sinking_common::sim("trawler", "1");
    let bursts = schedule.bursts();
    assert!(!bursts.is_empty(), "this sinking has one");
    let all = heard(
        &config,
        &schedule,
        schedule.hit_tick() - 1,
        schedule.end_tick(),
    );
    let of = |kind: CueKind| -> Vec<&SoundCue> {
        let cues = all.iter().map(|(cue, _)| cue);
        cues.filter(|cue| cue.kind == kind).collect()
    };
    assert_eq!(of(CueKind::Burst).len(), bursts.len());
    for burst in bursts {
        let boom = of(CueKind::Burst)
            .into_iter()
            .find(|cue| cue.tick == burst.at);
        let boom = boom.expect("heard as it bursts");
        assert!(boom.positional && boom.position == burst.opening.centre);
        let groans: Vec<f64> = of(CueKind::Strain)
            .into_iter()
            .filter(|cue| cue.position == burst.opening.centre)
            .map(|cue| cue.gain)
            .collect();
        assert!(groans.len() > 1, "warned of");
        assert!(groans.windows(2).all(|pair| pair[1] > pair[0]), "harder");
    }
}

#[test]
fn a_prop_struck_over_is_heard_meeting_her_floor_once_as_it_is_drawn_to() {
    use drawing::cue_planner::{FALLEN_GAIN, FALL_TICKS};
    use sim::prop_state::PropState;
    let (config, _) = sinking_common::sim_on("trawler", "7", true);
    let schedule = RunMatch::bots_only(&config).sim.schedule;
    let platforms = config.ship.platforms.len() as i32;
    let mut planner = CuePlanner::new(&config, platforms, schedule, -1);
    let with_props = |tick: i32| {
        let props: Vec<Arc<Snapshot>> = (config.ship.props.iter().enumerate())
            .map(|(index, prop)| {
                let mut state = PropState::new(index as i32);
                state.pos = prop.pos;
                if index == 0 {
                    (state.fell, state.fell_at) = (1, 105);
                }
                state.to_dict()
            })
            .collect();
        let mut made = snapshot(tick);
        made.insert("props".into(), SnapValue::Records(Arc::new(props)));
        made
    };
    let mut thuds = Vec::new();
    let mut before = with_props(100);
    for tick in 101..=130 {
        let now = with_props(tick);
        for cue in planner.plan(&before, &now, &[]) {
            if cue.kind == CueKind::Thud {
                thuds.push((tick, cue.gain));
            }
        }
        before = now;
    }
    assert_eq!(thuds, vec![(105 + FALL_TICKS, FALLEN_GAIN)]);
}

/// A match hands a resting prop's record out again; one struck over or slid is heard all the same.
#[test]
fn props_whose_records_are_handed_out_again_are_heard_as_those_made_anew() {
    use sim::prop_state::PropState;
    let (config, _) = sinking_common::sim_on("trawler", "7", true);
    let schedule = RunMatch::bots_only(&config).sim.schedule;
    let platforms = config.ship.platforms.len() as i32;
    let heard = |kept: bool| {
        let mut planner = CuePlanner::new(&config, platforms, Arc::clone(&schedule), -1);
        let mut states: Vec<PropState> = (config.ship.props.iter().enumerate())
            .map(|(index, prop)| {
                let mut state = PropState::new(index as i32);
                state.pos = prop.pos;
                state
            })
            .collect();
        let mut step = |tick: i32| {
            if tick == 105 {
                (states[0].fell, states[0].fell_at) = (1, tick);
            }
            states[1].vel.x = if (112..118).contains(&tick) { 3.0 } else { 0.0 };
            states[1].pos.x += states[1].vel.x / 30.0;
            let entries = states.iter_mut().map(|state| match kept {
                true => state.to_dict(),
                false => Arc::new((*state.to_dict()).clone()),
            });
            let props = Arc::new(entries.collect::<Vec<Arc<Snapshot>>>());
            let mut made = snapshot(tick);
            made.insert("props".into(), SnapValue::Records(props));
            made
        };
        let mut before = step(100);
        let mut cues = Vec::new();
        for tick in 101..=130 {
            let now = step(tick);
            let planned = planner.plan(&before, &now, &[]);
            cues.extend(planned.iter().map(|cue| format!("{tick} {cue:?}")));
            before = now;
        }
        cues
    };
    let (kept, anew) = (heard(true), heard(false));
    assert_eq!(kept, anew);
    let of = |kind: &str| kept.iter().filter(|cue| cue.contains(kind)).count();
    assert_eq!(
        of("Thud"),
        2,
        "one struck over, one stopped short: {kept:?}"
    );
}
