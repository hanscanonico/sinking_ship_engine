//! MatchAudio's readings of the match (`sound::readings`), held to what the Unity game's
//! MatchAudio, AmbienceMix and BonusSeeker read off the trawler's match.

use std::path::PathBuf;
use std::sync::Arc;

use drawing::sound_cue::{CueKind as DrawnKind, Ground as DrawnGround, SoundCue};
use sim::faces::Up;
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_config::MatchConfig;
use sim::room_index::RoomIndex;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::vec3::Vec3;
use sound::readings::*;
use sound::{CueKind, Ground, SoundKit};

/// The trawler's match on the fast clock, as `bots::config` makes one: made anew for each
/// test, as her schedule answers one thread at a time.
fn trawler() -> Arc<MatchConfig> {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    let args = MatchArgs::parse(&[
        "--ship=trawler".to_owned(),
        "--seed=1701".to_owned(),
        "--seats=8".to_owned(),
        "--fast".to_owned(),
        format!("--data={data}"),
    ]);
    let mut problems = Vec::new();
    RunMatch::chosen_config(&args, &mut problems)
        .unwrap_or_else(|| panic!("no match: {}", problems.join("; ")))
}

fn seat(piece: i32, pos: Vec3, out: bool) -> Arc<Snapshot> {
    let mut entry = Snapshot::new();
    entry.insert("piece".into(), SnapValue::Int(piece));
    entry.insert("pos".into(), SnapValue::Vec3(pos));
    entry.insert("out".into(), SnapValue::Bool(out));
    Arc::new(entry)
}

fn bonus(spot: i32) -> Arc<Snapshot> {
    let mut entry = Snapshot::new();
    entry.insert("spot".into(), SnapValue::Int(spot));
    Arc::new(entry)
}

fn snapshot(seats: Vec<Arc<Snapshot>>, bonuses: Vec<Arc<Snapshot>>) -> Snapshot {
    let mut snapshot = Snapshot::new();
    snapshot.insert("tick".into(), SnapValue::Int(0));
    snapshot.insert("seats".into(), SnapValue::Records(Arc::new(seats)));
    snapshot.insert("bonuses".into(), SnapValue::Records(Arc::new(bonuses)));
    snapshot
}

#[test]
fn the_ears_are_on_their_seats_piece_while_it_is_in() {
    let config = trawler();
    let whole = config.schedule().pose_at(0);
    let shot = snapshot(
        vec![
            seat(0, Vec3::ZERO, false),
            seat(3, Vec3::ZERO, false),
            seat(0, Vec3::ZERO, true),
        ],
        Vec::new(),
    );
    assert_eq!(eye_piece(&shot, 0, &whole), 0);
    assert_eq!(
        eye_piece(&shot, 1, &whole),
        0,
        "a piece she is not in while whole is her whole"
    );
    assert_eq!(eye_piece(&shot, 2, &whole), 0, "out");
    assert_eq!(eye_piece(&shot, -1, &whole), 0, "no seat's ears");
    assert_eq!(eye_piece(&shot, 9, &whole), 0, "past the seats");
}

#[test]
fn a_seat_in_one_of_her_rooms_is_enclosed() {
    let config = trawler();
    let layout = &config.ship;
    assert!(!layout.rooms.is_empty(), "the trawler has rooms");
    let rooms = RoomIndex::new(Arc::clone(layout));
    let room = &layout.rooms[0];
    let middle = room.area.get_center();
    let inside = Vec3::new(middle.x, room.floor_height, middle.y);
    let far = Vec3::new(middle.x + 1000.0, room.floor_height, middle.y);
    let shot = snapshot(
        vec![
            seat(0, inside, false),
            seat(0, far, false),
            seat(0, inside, true),
        ],
        Vec::new(),
    );
    let step = config.rules.step_height;
    assert!(enclosed(&rooms, &shot, 0, step));
    assert!(!enclosed(&rooms, &shot, 1, step), "off her");
    assert!(!enclosed(&rooms, &shot, 2, step), "out of the match");
    assert!(!enclosed(&rooms, &shot, -1, step), "no seat's ears");
}

#[test]
fn ears_below_the_sea_round_her_are_under() {
    let config = trawler();
    let pose = config.schedule().pose_at(0);
    assert!(ears_under(&pose, Vec3::new(1000.0, -1.0, 1000.0)));
    assert!(!ears_under(&pose, Vec3::new(1000.0, 1.0, 1000.0)));
    // A point of her own space carried out and back.
    let world = pose.transform * Vec3::new(1.0, 2.0, 0.5);
    let back = in_ship(&pose, world);
    assert!(back.distance_to(Vec3::new(1.0, 2.0, 0.5)) < 1e-9);
}

#[test]
fn the_water_is_read_in_the_listeners_cell_as_she_floods() {
    let config = trawler();
    let schedule = config.schedule();
    let end = if schedule.gone_tick() > 0 {
        schedule.gone_tick()
    } else {
        schedule.end_tick()
    };
    assert!(end > schedule.hit_tick(), "she sinks");
    let mut deepest: f64 = 0.0;
    let mut fastest: f64 = 0.0;
    let mut settled = false;
    let mut tick = schedule.hit_tick() + 30;
    while tick < end {
        let whole = schedule.pose_at(tick);
        let before = schedule.pose_at(tick - 30);
        let far = read_sinking(&whole, &before, 0, Vec3::new(1e4, 0.0, 1e4));
        assert_eq!(far.sink_rate, whole.sink - before.sink);
        assert_eq!(
            (far.cell_rise, far.cell_depth),
            (0.0, f64::NEG_INFINITY),
            "no cell off her"
        );
        settled |= far.sink_rate > 0.0;
        if let Some(cells) = whole.cells.as_ref().filter(|_| whole.pieces.is_empty()) {
            for cell in 0..whole.levels.len() as i32 {
                let middle = cells.box_of(cell).get_center();
                if whole.cell_at(middle) != cell {
                    continue;
                }
                let read = read_sinking(&whole, &before, 0, middle);
                let floor = Vec3::new(middle.x, cells.floor_of(cell), middle.z);
                let depth = whole.levels[cell as usize] - whole.world_height(floor);
                assert!((read.cell_depth - depth).abs() < 1e-12);
                assert_eq!(read.cell_rise, cell_rise(&whole, &before, cell));
                deepest = deepest.max(read.cell_depth);
                fastest = fastest.max(read.cell_rise);
            }
        }
        tick += 30 * 10;
    }
    assert!(settled, "she settles");
    assert!(deepest > 0.3, "a cell of hers floods: {deepest}");
    assert!(fastest > 0.0, "and the water is heard climbing it");
}

#[test]
fn the_finder_seeks_the_nearest_bonus_in_range() {
    let config = trawler();
    let layout = &config.ship;
    assert!(layout.bonus_spots.len() >= 2, "the trawler has bonus spots");
    let near = layout.bonus_spots[0].point;
    let feet = near + Vec3::new(0.5, 0.0, 0.0);
    let shot = snapshot(
        vec![seat(0, feet, false), seat(0, feet, true)],
        vec![bonus(1), bonus(0)],
    );
    let lying = aboard(&shot, layout);
    assert_eq!(lying.len(), 2);
    assert_eq!(lying[1].at, near);
    let (found, distance) = sought(&shot, layout, 0).expect("one is near");
    let other = feet.distance_to(layout.bonus_spots[1].point);
    if other < distance {
        assert_eq!(found.spot, 1);
    } else {
        assert_eq!(found.spot, 0);
        assert!((distance - 0.5).abs() < 1e-9);
    }
    assert_eq!(sought(&shot, layout, 1), None, "out");
    assert_eq!(sought(&shot, layout, -1), None, "no seat's ears");
    let far = snapshot(
        vec![seat(0, near + Vec3::new(500.0, 0.0, 0.0), false)],
        vec![bonus(0)],
    );
    assert_eq!(sought(&far, layout, 0), None, "out of range");
}

#[test]
fn the_finder_seeks_on_the_floor_underfoot_only() {
    let config = trawler();
    let layout = &config.ship;
    let spot = layout.bonus_spots[0].point;
    let standing = |rise: f64| {
        snapshot(
            vec![seat(0, spot + Vec3::new(0.5, rise, 0.0), false)],
            vec![bonus(0)],
        )
    };
    assert!(
        sought(&standing(0.9), layout, 0).is_some(),
        "a jump over it"
    );
    for rise in [2.3, -2.3] {
        assert_eq!(
            sought(&standing(rise), layout, 0),
            None,
            "a floor {rise} m off"
        );
    }
    // On her side, her deck's up is across the seat's floor: a bonus beside it is on it.
    let mut rolled = standing(2.3);
    rolled.insert(
        "up".into(),
        SnapValue::Ints(Arc::new(vec![Up::Starboard as i32])),
    );
    assert!(sought(&rolled, layout, 0).is_some(), "rolled");
}

#[test]
fn the_surroundings_are_the_ears_height_over_the_sea() {
    let ears = surroundings(
        5.0,
        true,
        false,
        Sinking {
            sink_rate: 0.1,
            cell_rise: 0.2,
            cell_depth: 0.5,
        },
    );
    assert!((ears.above_sea - (5.0 - EYE_HEIGHT) as f32).abs() < 1e-6);
    assert!(ears.under && !ears.enclosed);
    assert_eq!(
        (ears.sink_rate, ears.cell_rise, ears.cell_depth),
        (0.1, 0.2, 0.5)
    );
    assert_eq!(Sinking::default().cell_depth, f64::NEG_INFINITY);
}

const DRAWN: [DrawnKind; 26] = [
    DrawnKind::Footstep,
    DrawnKind::Grunt,
    DrawnKind::Whoosh,
    DrawnKind::Impact,
    DrawnKind::Vault,
    DrawnKind::Fall,
    DrawnKind::Landing,
    DrawnKind::Splash,
    DrawnKind::WinSting,
    DrawnKind::LossSting,
    DrawnKind::Creak,
    DrawnKind::Groan,
    DrawnKind::Flood,
    DrawnKind::Horn,
    DrawnKind::Collapse,
    DrawnKind::Stroke,
    DrawnKind::Scrape,
    DrawnKind::Thud,
    DrawnKind::Crack,
    DrawnKind::Holed,
    DrawnKind::Pour,
    DrawnKind::Grab,
    DrawnKind::BonusTaken,
    DrawnKind::DoubleLifeSpent,
    DrawnKind::Hum,
    DrawnKind::Seek,
];

#[test]
fn every_cue_cueplanner_makes_is_a_kind_of_the_kit_with_files() {
    let kit = SoundKit::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/audio"))
        .expect("the kit");
    let mut kinds = std::collections::BTreeSet::new();
    for drawn in DRAWN {
        for ground in [DrawnGround::Wood, DrawnGround::Metal, DrawnGround::Wet] {
            let mut cue = SoundCue::new(drawn, 7, 2);
            cue.on = ground;
            cue.gain = 0.5;
            cue.heavy = true;
            let mapped = cue_of(&cue, glam::Vec3::X).expect("a kind of the kit");
            assert_eq!(format!("{:?}", mapped.kind), drawn.name());
            assert_eq!(format!("{:?}", mapped.on), ground.name());
            assert_eq!(
                (mapped.seat, mapped.gain, mapped.heavy, mapped.positional),
                (Some(2), 0.5, true, false)
            );
            assert_eq!(mapped.at, glam::Vec3::ZERO, "in the head");
            let files = kit.files(mapped.kind, mapped.on);
            assert!(!files.is_empty(), "{drawn:?} on {ground:?} has files");
            for name in files {
                assert!(kit.path(name).is_some_and(|p| p.is_file()), "{name}");
            }
            kinds.insert(mapped.kind);
        }
    }
    assert_eq!(kinds.len(), CueKind::ALL.len(), "one to one");
    let mut placed = SoundCue::new(DrawnKind::Groan, 1, -1);
    placed.positional = true;
    let mapped = cue_of(&placed, glam::Vec3::new(1.0, 2.0, 3.0)).unwrap();
    assert_eq!(
        (mapped.seat, mapped.at, mapped.on),
        (None, glam::Vec3::new(1.0, 2.0, 3.0), Ground::Wood)
    );
    assert_eq!(Ground::from_name("Mud"), None);
    assert_eq!(CueKind::from_name("footstep"), None, "by C#'s names");
}
