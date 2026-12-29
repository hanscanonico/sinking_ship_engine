use super::crowd::clips_of;
use super::figures::ready_figure;
use super::holds::{on_ring, RING_EDGE};
use super::outfit::skin_set;
use super::posing::BACK_EASE;
use super::stands::HEAD;
use super::*;
use crate::bones::{blend, globals_into, over_legs, turn_of, Bones};
use crate::grasp::{self, Toward};
use crate::posture::{drawn_in, held_or_eased, out_of_body, parted, Posture};
use crate::worn_parts::faced;
use drawing::figure_move::FigureMove;
use drawing::figure_sway::{self, Around, Bend};
use drawing::people_fx;
use drawing::seat_figures::Footing;
use shoal_asset::bake::{default_cache_dir, load_or_bake_figures, BakeOptions};
use shoal_asset::figure::{Channel, Clip, Figure, FigurePart, Skeleton, Track, Trs};
use shoal_jobs::JobPool;
use shoal_render::{SkinnedVertex, Vertex};
use sim::player_state::{PlayerAction, PlayerState};
use std::sync::OnceLock;

/// `assets/figures` by file name, in the crowd's order, without pictures: read once.
pub(crate) fn filed_figures() -> &'static [(String, Figure)] {
    static FILED: OnceLock<Vec<(String, Figure)>> = OnceLock::new();
    FILED.get_or_init(|| {
        figure_paths()
            .iter()
            .map(|path| {
                let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                let figure = shoal_asset::figure::load_figure_meshes(path)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
                (name, figure)
            })
            .collect()
    })
}

/// Hips at 0.9 m over a leg that hangs straight down to an ankle 0.1 m up, twice.
fn legged() -> (Skeleton, Bones) {
    let names = [
        "hips", "thigh_l", "calf_l", "foot_l", "thigh_r", "calf_r", "foot_r",
    ];
    let down = |by: f32| Trs {
        t: Vec3::new(0.0, -by, 0.0),
        ..Trs::default()
    };
    let hip = |side: f32| Trs {
        t: Vec3::new(0.0, 0.0, side),
        ..Trs::default()
    };
    let hips = Trs {
        t: Vec3::new(0.0, 0.9, 0.0),
        ..Trs::default()
    };
    let skeleton = Skeleton {
        names: names.iter().map(|n| n.to_string()).collect(),
        parents: vec![None, Some(0), Some(1), Some(2), Some(0), Some(4), Some(5)],
        rest: vec![
            hips,
            hip(-0.1),
            down(0.4),
            down(0.4),
            hip(0.1),
            down(0.4),
            down(0.4),
        ],
        joint_nodes: Vec::new(),
        inverse_bind: Vec::new(),
    };
    let bones = Bones::of(&skeleton);
    (skeleton, bones)
}

#[test]
fn a_foot_under_her_floor_is_lifted_onto_it_and_the_other_left() {
    let (skeleton, bones) = legged();
    let mut posture = Posture::of(&skeleton, &bones, skeleton.rest.clone());
    let floor = |foot: Vec3| Some(if foot.z < 0.0 { 0.3 } else { -0.2 });
    posture.plant_feet(Mat4::IDENTITY, Vec3::X, floor, |ankles, _| ankles);

    let globals = posture.globals().to_vec();
    let at = |node: usize| globals[node].w_axis.truncate();
    assert!(
        (at(3) - Vec3::new(0.0, 0.4, -0.1)).length() < 1e-3,
        "{}",
        at(3)
    );
    assert!(at(2).x > 0.2, "its knee bends ahead: {}", at(2));
    let sole = globals[3].transform_vector3(Vec3::Y);
    assert!(
        (sole - Vec3::Y).length() < 1e-3,
        "its sole is turned: {sole}"
    );
    assert_eq!(posture.pose[4..], skeleton.rest[4..]);
}

/// Root, hips and a nodding head; a body, its LOD1, a cap and a bowler.
pub fn small_figure() -> Figure {
    let rest = vec![
        Trs::default(),
        Trs {
            t: Vec3::new(0.0, 0.9, 0.0),
            ..Trs::default()
        },
        Trs {
            t: Vec3::new(0.0, 0.7, 0.0),
            ..Trs::default()
        },
    ];
    let clips = FigureMove::ALL
        .iter()
        .map(|m| Clip {
            name: m.name().to_owned(),
            duration: 1.0,
            tracks: vec![Track {
                node: 2,
                channel: Channel::Rotation,
                times: vec![0.0, 1.0],
                values: vec![Quat::IDENTITY.into(), Quat::from_rotation_x(0.5).into()],
                step: false,
            }],
        })
        .collect();
    let part = |name: &str, faces: usize| FigurePart {
        name: name.to_owned(),
        vertices: vec![
            SkinnedVertex {
                base: Vertex {
                    pos: [0.0, 0.0, 0.0],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    uv: [0.0, 0.0],
                    uv1: [0, 0],
                },
                joints: [0; 4],
                weights: [1.0, 0.0, 0.0, 0.0],
            };
            3
        ],
        indices: (0..faces * 3).map(|i| (i % 3) as u32).collect(),
        material: None,
        morphs: Vec::new(),
    };
    Figure {
        skeleton: Skeleton {
            names: vec!["Root".into(), "pelvis".into(), "head".into()],
            parents: vec![None, Some(0), Some(1)],
            rest,
            joint_nodes: vec![0, 1, 2],
            inverse_bind: vec![Mat4::IDENTITY; 3],
        },
        clips,
        parts: vec![
            part("Body", 100),
            part("Body_LOD1", 30),
            part("Cap", 10),
            part("Bowler", 10),
        ],
        materials: Vec::new(),
        images: Vec::new(),
    }
}

fn rules() -> BrawlRules {
    BrawlRules::default()
}

/// Ahead of the eye down -Z, the first `behind` of them behind it.
fn row(seats: usize, behind: usize) -> Vec<Stand> {
    let entry = Arc::new(PlayerState::new(0).to_dict());
    (0..seats)
        .map(|seat| {
            let z = if seat < behind {
                10.0 + seat as f32 * 3.0
            } else {
                -(2.0 + (seat - behind) as f32 * 3.0)
            };
            Stand {
                seat,
                piece: Mat4::IDENTITY,
                feet: Vec3::new(0.0, 0.0, z),
                stands: Quat::IDENTITY,
                entry: Arc::clone(&entry),
                sea: 0.6,
                inside: false,
                up: Vec3::Y,
                held: false,
                swims: false,
                own: false,
                ring: None,
                climbs: None,
            }
        })
        .collect()
}

#[test]
fn a_rings_holder_has_a_palm_on_either_side_of_it() {
    let ring = HeldRing {
        middle: Vec3::new(0.0, 1.12, 0.32),
        up: Vec3::Y,
        facing: Vec3::Z,
    };
    for figure in readied_figures().iter() {
        let bones = Bones::of(&figure.skeleton);
        let mut pose = figure.skeleton.rest.clone();
        let head = (Vec3::Y * HEAD, Quat::IDENTITY);
        let reaches = on_ring(&ring);
        grasp::bring(
            (figure, &bones),
            (Mat4::IDENTITY, head),
            &reaches,
            &[],
            &mut pose,
        );
        let mut globals = Vec::new();
        globals_into(&figure.skeleton, &pose, &mut globals);
        let [left, right] = grasp::palms(&bones, &globals).map(|palm| palm.at - ring.middle);
        assert!(left.x > 0.3 && right.x < -0.3, "{left} {right}");
        for palm in [left, right] {
            assert!((palm.length() - RING_EDGE).abs() < 0.01, "{palm}");
        }
    }
}

fn eye() -> Eye {
    Eye::new(
        Vec3::new(0.0, 1.6, 0.0),
        Vec3::NEG_Z,
        70f32.to_radians(),
        16.0 / 9.0,
    )
}

fn aboard(ship: &str) -> sim::match_sim::MatchSim {
    let args = sim::match_args::MatchArgs::parse(&[
        format!("--ship={ship}"),
        "--seed=1".to_owned(),
        "--seats=6".to_owned(),
        format!("--data={}", bots::data_root()),
    ]);
    let config = sim::match_args::RunMatch::chosen_config(&args, &mut Vec::new())
        .expect("a match aboard her");
    sim::match_sim::MatchSim::create(&config)
}

#[test]
fn a_seat_walks_at_the_wall_that_stops_it_and_at_nothing_it_passes() {
    let sim = aboard("trawler");
    let surfaces = sim.surfaces.borrow();
    let met = |x: f64, stick: [i32; 2], speed: f64| {
        let mut seen = view::tests::seen(0, 0, view::EYE_HEIGHT, view::EYE_HEIGHT);
        seen.rules = Arc::clone(&sim.config.rules);
        seen.seats[0].feet = sim::Vec3::new(x, 2.3, 0.0);
        seen.seats[0].vel = sim::Vec3::new(0.0, 0.0, speed);
        let mut seat = PlayerState::new(0);
        seat.last_move = sim::vec2i::Vec2i::new(stick[0], stick[1]);
        let between = Between {
            then: &seen,
            now: &seen,
            alpha: 1.0,
        };
        walked_at(between, &surfaces, 0, &seat.to_dict())
    };
    // The wheelhouse's after wall faces forward at x -7.9.
    let wall = met(-7.5, [-127, 0], 0.0).expect("the wall it walks at");
    assert!(wall.toward.distance(Vec3::X) < 1e-3, "{wall:?}");
    assert!((wall.away - 0.4).abs() < 1e-3, "{wall:?}");
    assert_eq!(met(-7.5, [0, 0], 0.0), None, "it stands by it");
    assert_eq!(met(-7.5, [127, 0], 0.0), None, "it walks off");
    assert_eq!(met(-7.5, [-90, 90], 2.0), None, "it goes along it");
    assert_eq!(met(-7.2, [-127, 0], 0.0), None, "it is not there yet");
}

/// Up the ferry's ladder at x -26.5, then over the railing at its head.
#[test]
fn a_climbers_hands_are_on_the_rungs_then_on_the_rail_its_feet_go_over() {
    let sim = aboard("ferry");
    let surfaces = sim.surfaces.borrow();
    let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
    let deck = 4.8;
    let mut seat = PlayerState::new(0);
    seat.body = PlayerBody::Swimming;
    (seat.climb_left, seat.climb_to) = (20, sim::Vec3::new(-26.5, deck, 5.6));
    let drawn = |feet: Vec3| {
        let mut seen = view::tests::seen(0, 0, view::EYE_HEIGHT, view::EYE_HEIGHT);
        seen.rules = Arc::clone(&sim.config.rules);
        let mut crowd = Crowd::new(figures.clone(), 1, rules());
        let mut stands = row(1, 0);
        stands[0].entry = Arc::new(seat.to_dict());
        stands[0].feet = feet;
        stands[0].stands = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        stands[0].climbs = climbs_by(&seen, &surfaces, &stands[0]);
        for _ in 0..60 {
            crowd.pose_on(&stands, &[], None, 1.0 / 60.0, None, None);
        }
        let (marks, at) = (crowd.kept(0).marks.unwrap(), crowd.placed()[0].transform);
        let world = |ends: [Vec3; 2]| ends.map(|end| at.transform_point3(end));
        (
            world(marks.hands),
            world(marks.feet),
            stands[0].climbs.clone(),
        )
    };
    let rail = deck as f32 + sim.config.rules.railing_height as f32;
    for at in 0..12 {
        let feet = Vec3::new(-26.5, -1.0 + (0.31 * at as f32), 7.3);
        let (hands, _, climbs) = drawn(feet);
        for (hand, reach) in hands.iter().zip(&climbs.unwrap().hands) {
            let Toward::Point(rung) = reach.to else {
                unreachable!()
            };
            let off = hand.distance(rung);
            assert!(off < 0.14, "{at}: a hand {off} m off its rung at {rung}");
        }
    }
    // As the body goes over the railing, 35 cm under its top as the sim has it.
    let (_, feet, climbs) = drawn(Vec3::new(-26.5, rail - 0.35, 6.4));
    assert!(
        (climbs.unwrap().over.y - rail).abs() < 1e-4,
        "it goes over it"
    );
    for foot in feet {
        assert!(foot.y > rail, "a foot {} m under the rail", rail - foot.y);
    }
    let (hands, _, _) = drawn(Vec3::new(-26.5, rail - 0.9, 6.8));
    for hand in hands {
        let off = hand.y - rail;
        assert!(off.abs() < 0.15, "a hand {off} m over it");
    }
}

#[test]
fn a_swimmer_that_her_side_stops_is_at_it_and_a_seat_in_the_air_is_not() {
    let sim = aboard("tug");
    let surfaces = sim.surfaces.borrow();
    let looking = |z: f64, body: PlayerBody, stick: i32, facing: f64| {
        let mut seen = view::tests::seen(0, 0, view::EYE_HEIGHT, view::EYE_HEIGHT);
        seen.rules = Arc::clone(&sim.config.rules);
        seen.seats[0].feet = sim::Vec3::new(-7.0, -2.0, z);
        seen.seats[0].vel = sim::Vec3::ZERO;
        seen.seats[0].body = body;
        seen.seats[0].facing = facing;
        let mut seat = PlayerState::new(0);
        seat.last_move = sim::vec2i::Vec2i::new(0, stick);
        let between = Between {
            then: &seen,
            now: &seen,
            alpha: 1.0,
        };
        walked_at(between, &surfaces, 0, &seat.to_dict())
    };
    let met = |z: f64, body: PlayerBody| looking(z, body, 127, 0.0);
    // In from the open sea, to where her side first is in reach.
    let reached = (0..400)
        .map(|step| -8.0 + (f64::from(step) * 0.01))
        .find_map(|z| met(z, PlayerBody::Swimming).map(|wall| (z, wall)));
    let (z, wall) = reached.expect("her side");
    assert!(wall.toward.z < -0.8, "{wall:?}");
    assert!((wall.away - 0.55).abs() < 0.03, "{wall:?}");
    assert_eq!(met(z - 0.5, PlayerBody::Swimming), None, "open water");
    assert_eq!(met(z, PlayerBody::Airborne), None, "in the air");
    let at_it = std::f64::consts::FRAC_PI_2;
    let off_it = -at_it;
    let held = |stick, facing| looking(z, PlayerBody::Swimming, stick, facing);
    assert!(held(0, at_it).is_some(), "treading water, its face to her");
    assert_eq!(held(0, off_it), None, "its back to her");
    assert_eq!(held(-127, at_it), None, "it swims off");
    let stood = looking(z, PlayerBody::Grounded, 0, at_it);
    assert_eq!(stood, None, "a seat on its feet stands by a wall");
}

/// The tug's bulwark stands 0.7 m over her towing deck, whose ladders are at x -9.5.
#[test]
fn what_is_climbed_over_is_her_bulwark_from_the_sea_and_a_ledge_in_a_room() {
    let sim = aboard("tug");
    let surfaces = sim.surfaces.borrow();
    let over = |feet: sim::Vec3, to: sim::Vec3, climbing: i32| {
        let mut seen = view::tests::seen(0, 0, view::EYE_HEIGHT, view::EYE_HEIGHT);
        seen.seats[0].feet = feet;
        let mut seat = PlayerState::new(0);
        (seat.climb_left, seat.climb_to) = (climbing, to);
        climbed_over(&seen, &surfaces, 0, &seat.to_dict())
    };
    let beside = |x: f64| sim::Vec3::new(x, -1.0, -4.65);
    let deck = |x: f64| sim::Vec3::new(x, 0.0, -3.6);
    let bulwark = over(beside(-7.0), deck(-7.0), 9).expect("an edge");
    assert!((bulwark - 0.7).abs() < 0.05, "{bulwark}");
    let within = sim::Vec3::new(-7.0, -1.0, -3.0);
    assert_eq!(over(within, deck(-7.0), 9), Some(0.0), "in a room of hers");
    assert_eq!(over(beside(-7.0), deck(-7.0), 0), None, "not climbing");
    assert_eq!(over(beside(-9.5), deck(-9.5), 9), None, "by a ladder");
}

/// The trawler's wheelhouse's after wall is at x -8.
#[test]
fn a_back_bent_at_a_wall_straightens_till_its_crown_is_this_side_of_it() {
    let sim = aboard("trawler");
    let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
    let walls = Walls {
        surfaces: &surfaces,
        stairs: &Grand::default(),
        laid: &Underfoot::default(),
        pose: &pose,
    };
    let feet = Vec3::new(-7.5, 2.3, 0.0);
    let hold = |crown: Vec3| walls.hold(feet, crown);
    // Bent forward at the wall, then thrown back at it.
    let quarter = std::f32::consts::FRAC_PI_2;
    for (turned, by) in [(-quarter, 1.2), (quarter, -1.0)] {
        let figure = Mat4::from_rotation_translation(Quat::from_rotation_y(turned), feet);
        for (name, filed) in filed_figures() {
            let (skeleton, bones) = (&filed.skeleton, Bones::of(&filed.skeleton));
            let mut posture = Posture::of(skeleton, &bones, skeleton.rest.clone());
            posture.bend_spine(Quat::from_rotation_x(by));
            let of = |posture: &mut Posture| figure.transform_point3(posture.marks().crown());
            let bent = of(&mut posture);
            assert!(bent.x < -8.0, "{name}: {bent} is this side of the wall");
            let (unbent, crown) = posture.hold_crown(figure, 0.0, hold);
            assert!(of(&mut posture).distance(crown) < 1e-4, "{name}");
            assert!(unbent.x > 0.1 && unbent.y == 0.0, "{name}: {unbent}");
            assert!(crown.x > -8.0 + 0.1, "{name}: {crown} by {by}");
            assert!(crown.y > bent.y, "{name}: {crown} no more upright");
            let left = hold(crown);
            assert!(left.length() < 0.05, "{name}: its feet moved by {left}");
        }
    }
}

#[test]
fn a_foot_that_is_down_stays_there_whichever_way_the_body_goes_and_the_chest_keeps_its_way() {
    let figure = &filed_figures()[0].1;
    let (skeleton, bones) = (&figure.skeleton, Bones::of(&figure.skeleton));
    let look = (0..200).map(FigureLook::new).find(|look| look.figure == 0);
    let look = look.unwrap();
    let (mut pose, mut blended, mut globals) = (Vec::new(), Vec::new(), Vec::new());
    let step = 1.0 / 60.0;
    for told in [FigureMove::Idle, FigureMove::Shove] {
        for toward in [0.0_f32, 45.0, 90.0, 135.0, 180.0, -45.0, -90.0, -135.0] {
            let toward = toward.to_radians();
            let way = Vec3::new(toward.cos(), 0.0, -toward.sin());
            for speed in [0.9, 1.8, 2.7] {
                let mut seat = drawing::seat_figure::SeatFigure::new(&look, &clips_of(figure));
                seat.gait.toward = toward;
                let mut was: Option<[Vec3; 2]> = None;
                let (mut slid, mut down) = (0.0, 0);
                for n in 0..300 {
                    let feet = way * speed * step * n as f32;
                    let frame = seat.show(feet, Quat::IDENTITY, told, speed, 0.0, step);
                    blend(figure, &frame.clips, &mut pose, &mut blended);
                    let chest = turn_of(skeleton, &blended, bones.spine[2]);
                    let legs = (&frame.legs[..], frame.legs_turn);
                    over_legs(figure, &bones, legs, &mut pose, &mut blended);
                    let kept = turn_of(skeleton, &blended, bones.spine[2]);
                    assert!(kept.angle_between(chest) < 1e-2, "{told:?} {toward}");
                    globals_into(skeleton, &blended, &mut globals);
                    let now = bones.feet.map(|f| {
                        let ankle = globals[f.unwrap()].w_axis.truncate();
                        frame.transform.transform_point3(ankle)
                    });
                    let low = usize::from(now[1].y < now[0].y);
                    if let Some(was) = was.filter(|_| n > 120 && now[low].y < 0.12) {
                        down += 1;
                        slid += (now[low] - was[low]).with_y(0.0).length() / step / speed;
                    }
                    was = Some(now);
                }
                let slid = slid / down as f32;
                // A body that goes and feet that do not would make it 1.
                assert!(
                    down > 60 && slid < 0.5,
                    "{told:?} {toward} at {speed}: {slid}"
                );
            }
        }
    }
}

fn blended<'a>(
    figure: &'a Figure,
    bones: &'a Bones,
    clips: &[drawing::seat_figure::ClipPlay],
) -> Posture<'a> {
    let mut pose = Vec::new();
    blend(figure, clips, &mut Vec::new(), &mut pose);
    Posture::of(&figure.skeleton, bones, pose)
}

#[test]
fn no_arm_is_past_a_wall_a_body_stands_at_nor_through_its_own_chest() {
    let moves = [
        FigureMove::Idle,
        FigureMove::Run,
        FigureMove::Windup,
        FigureMove::Shove,
        FigureMove::Stagger,
        FigureMove::Brace,
    ];
    for (which, (name, figure)) in filed_figures().iter().enumerate() {
        let look = (0..200).map(FigureLook::new).find(|l| l.figure == which);
        let look = look.unwrap();
        let bones = Bones::of(&figure.skeleton);
        let mut seat = drawing::seat_figure::SeatFigure::new(&look, &clips_of(figure));
        for told in moves {
            for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                for tenth in 0..10 {
                    let share = tenth as f32 * 0.1;
                    let frame = seat.pose(Vec3::ZERO, Quat::IDENTITY, told, share, 0.0);
                    let on_her = frame.transform;
                    let held = |joint: Vec3, off: f32| {
                        let level = joint.with_y(0.0);
                        let (out, far) = (level.dot(way), level.length());
                        let past = out + off * out / far.max(1e-4) - 0.4;
                        match past > 0.0 {
                            true => -level * (past / out),
                            false => Vec3::ZERO,
                        }
                    };
                    let mut posture = blended(figure, &bones, &frame.clips);
                    posture.hold_arms(on_her, held, (&mut [Vec3::ZERO; 2], 0.1));
                    let globals = posture.globals();
                    let at = |node: Option<usize>| {
                        on_her.transform_point3(globals[node.unwrap()].w_axis.truncate())
                    };
                    let hips = at(bones.spine.first().copied());
                    let back = at(bones.neck) - hips;
                    for side in 0..2 {
                        let (elbow, wrist) = (at(bones.forearms[side]), at(bones.hands[side]));
                        let what = format!("{name} {told:?} {share} {way} {side}");
                        for (joint, most) in [(elbow, 0.05), (wrist, 0.0)] {
                            let past = joint.dot(way) - 0.4;
                            assert!(past < most, "{what}: {past} m past");
                        }
                        for limb in [elbow, elbow.lerp(wrist, 0.5), wrist] {
                            let on = (limb - hips).dot(back) / back.length_squared();
                            let near = limb.distance(hips + back * on.clamp(0.0, 1.1));
                            assert!(near > 0.08, "{what}: {near} m from its back");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_shove_goes_to_the_nearest_chest_ahead_of_the_eye_and_within_its_reach() {
    let mut rules = rules();
    (rules.shove_reach, rules.shove_cone_deg, rules.body_radius) = (0.9, 40.0, 0.4);
    let mut crowd = Crowd::new(vec![small_figure()], 4, rules);
    let mut stands = row(4, 0);
    let at = [Vec3::ZERO, Vec3::X * 1.5, Vec3::X, Vec3::Z * 0.9];
    for (stand, at) in stands.iter_mut().zip(at) {
        stand.feet = at;
    }
    stands[0].own = true;
    crowd.pose(&stands, &[], None, 1.0 / 60.0);
    let eye = Vec3::Y * 1.6;
    let near = |ahead: Vec3, at: Vec3| {
        let chest = crowd.chest_ahead(eye, ahead).expect("a chest");
        chest.with_y(0.0).distance(at) < 0.3
    };
    assert!(near(Vec3::X, Vec3::X), "the nearer of two in line");
    assert!(near(Vec3::Z, Vec3::Z * 0.9));
    assert_eq!(crowd.chest_ahead(eye, Vec3::NEG_X), None, "behind");
    assert_eq!(crowd.chest_ahead(eye - Vec3::X, Vec3::X), None, "too far");
}

/// Another stood as near as two bodies do and leaning in, square on or a little aside.
#[test]
fn no_hand_is_in_another_body_it_stands_against() {
    let moves = [FigureMove::Idle, FigureMove::Shove, FigureMove::Brace];
    let mut met = 0;
    for (which, (name, figure)) in filed_figures().iter().enumerate() {
        let look = (0..200).map(FigureLook::new).find(|l| l.figure == which);
        let bones = Bones::of(&figure.skeleton);
        let mut seat = drawing::seat_figure::SeatFigure::new(&look.unwrap(), &clips_of(figure));
        for (told, aside, tenth) in moves.into_iter().flat_map(|told| {
            [-0.15, 0.0, 0.15]
                .into_iter()
                .flat_map(move |aside| (0..10).map(move |tenth| (told, aside, tenth)))
        }) {
            let share = tenth as f32 * 0.1;
            let on_her = seat
                .pose(Vec3::ZERO, Quat::IDENTITY, told, share, 0.0)
                .transform;
            let frame = seat.pose(Vec3::ZERO, Quat::IDENTITY, told, share, 0.0);
            let trunk = [(0.75, 0.9), (0.65, 1.45), (0.6, 1.7)]
                .map(|(ahead, up)| Vec3::new(ahead, up, aside));
            let inside = |wrist: Vec3| out_of_body(Vec3::ZERO, wrist, 0.0, &trunk).length();
            let wrists = |eased: &mut [Vec3; 2], held: bool| {
                let mut posture = blended(figure, &bones, &frame.clips);
                let out = |joint: Vec3, off: f32| match held {
                    true => out_of_body(Vec3::ZERO, joint, off, &trunk),
                    false => Vec3::ZERO,
                };
                posture.hold_arms(on_her, out, (eased, 1.0));
                let globals = posture.globals();
                bones
                    .hands
                    .map(|hand| on_her.transform_point3(globals[hand.unwrap()].w_axis.truncate()))
            };
            let was = wrists(&mut [Vec3::ZERO; 2], false).map(inside);
            met += was.iter().filter(|by| **by > 0.03).count();
            for by in wrists(&mut [Vec3::ZERO; 2], true).map(inside) {
                assert!(
                    by < 0.01,
                    "{name} {told:?} {share} {aside}: {by} m in, was {was:?}"
                );
            }
        }
    }
    assert!(met > 20, "{met} hands would have been in it");
    let trunk = [Vec3::new(0.7, 0.9, 0.0), Vec3::new(0.7, 1.4, 0.0), Vec3::X];
    let beside = Vec3::new(0.7, 1.2, 0.3);
    assert_eq!(out_of_body(Vec3::ZERO, beside, 0.02, &trunk), Vec3::ZERO);
}

/// A shove of 11 m/s, held three ticks by its hit-stop.
#[test]
fn a_head_thrown_by_a_shove_goes_far_but_not_all_at_once() {
    let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
    let step = 1.0 / 60.0;
    for speed in [0.0, 4.0] {
        for degrees in [0.0_f64, 90.0, 180.0, 270.0] {
            let mut crowd = Crowd::new(figures.clone(), 1, rules());
            let mut stands = row(1, 0);
            let mut player = PlayerState::new(0);
            player.last_hit_at = 1;
            player.vel = sim::Vec3::new(speed, 0.0, 0.0);
            let way = degrees.to_radians();
            let knock = sim::Vec3::new(11.0 * way.cos(), 0.0, 11.0 * way.sin());
            let mut crowns = Vec::new();
            for n in 0..90 {
                if n == 60 {
                    player.last_hit_at = 90;
                    player.stagger_ticks = 20;
                    player.hitstop = 3;
                    player.held_vel = knock;
                    player.vel = sim::Vec3::ZERO;
                }
                if n == 66 {
                    player.hitstop = 0;
                    player.vel = knock;
                }
                stands[0].entry = Arc::new(player.to_dict());
                crowd.pose(&stands, &[], None, step);
                let transform = crowd.placed()[0].transform;
                let feet = transform.w_axis.truncate();
                let crown = crowd.kept(0).marks.unwrap().crown();
                crowns.push(transform.transform_point3(crown) - feet);
            }
            let thrown = &crowns[58..];
            let most = |over: usize| {
                let moved = thrown.windows(over + 1).map(|w| w[0].distance(w[over]));
                moved.fold(0.0, f32::max)
            };
            let far = thrown.iter().map(|at| at.distance(thrown[0]));
            let far = far.fold(0.0, f32::max);
            let fast = most(2) / (2.0 * step);
            assert!(fast < 14.0, "{degrees} at {speed}: {fast} m/s");
            // Shoved from behind it runs on, thrown less.
            let least = if degrees == 0.0 { 0.3 } else { 0.6 };
            assert!(far > least, "{degrees} at {speed}: {far} m in all");
        }
    }
}

#[test]
fn a_figure_stood_back_from_a_wall_is_placed_so_and_comes_forward_evenly() {
    let mut crowd = Crowd::new(vec![small_figure()], 1, rules());
    let stands = row(1, 0);
    crowd.kept_mut(0).poise.backed = Vec3::new(0.5, 0.0, 0.0);
    crowd.pose(&stands, &[], None, 0.1);
    let left = 0.5 - BACK_EASE * 0.1;
    let backed = crowd.kept(0).poise.backed;
    assert!((backed.x - left).abs() < 1e-5);
    let stood = stands[0].feet + backed;
    let placed = crowd.placed()[0].transform.w_axis.truncate();
    assert!(placed.distance(stood) < 1e-4, "{placed}");
    let holder = crowd.kept(0).holder.w_axis.truncate();
    assert!(holder.distance(stood) < 1e-4, "{holder}");
    for _ in 0..10 {
        crowd.pose(&stands, &[], None, 0.1);
    }
    assert_eq!(crowd.kept(0).poise.backed, Vec3::ZERO);
    // Held further at once, let go no faster than it may.
    let (near, far) = (Vec3::X * 0.1, Vec3::X * 0.4);
    assert_eq!(held_or_eased(near, far, 0.05), far);
    assert!((held_or_eased(far, near, 0.05).x - 0.35).abs() < 1e-6);
}

/// Two face to face as near as two bodies stand, square on or a little aside.
#[test]
fn two_heads_that_lean_into_each_other_part_and_come_to_rest() {
    let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
    let mut met = 0;
    for (bracing, action) in [
        (true, PlayerAction::Idle),
        (false, PlayerAction::Windup),
        (false, PlayerAction::Active),
    ] {
        for aside in [0.0, 0.15, 0.3] {
            let mut crowd = Crowd::new(figures.clone(), 2, rules());
            let mut stands = row(2, 0);
            for (seat, stand) in stands.iter_mut().enumerate() {
                let mut player = PlayerState::new(seat as i32);
                (player.bracing, player.action) = (bracing, action);
                stand.entry = Arc::new(player.to_dict());
                stand.held = true;
                stand.stands = Quat::from_rotation_y(std::f32::consts::PI * seat as f32);
                stand.feet = Vec3::new(0.8 * seat as f32, 0.0, aside * seat as f32);
            }
            let mut was = [Vec3::ZERO; 2];
            for n in 0..180 {
                crowd.pose(&stands, &[], None, 1.0 / 60.0);
                let now = [0, 1].map(|seat| {
                    let crown = crowd.kept(seat).marks.unwrap().crown();
                    crowd.placed()[seat].transform.transform_point3(crown)
                });
                if n > 60 {
                    let near = now[0].distance(now[1]);
                    assert!(near > 0.22, "{action:?} {aside}: {near} m apart");
                    let moved = now[0].distance(was[0]).max(now[1].distance(was[1]));
                    assert!(moved < 0.02, "{action:?} {aside}: {moved} m in a frame");
                }
                was = now;
            }
            let own = [0, 1].map(|seat| stands[seat].feet + crowd.kept(seat).poise.crown.unwrap());
            met += usize::from(own[0].distance(own[1]) < 0.2);
        }
    }
    assert!(met > 0, "none would have met");
    let feet = [Vec3::ZERO, Vec3::X];
    let apart = [Vec3::new(0.3, 1.6, 0.0), Vec3::new(0.7, 1.6, 0.0)];
    assert_eq!(parted(feet, apart), Vec3::ZERO);
    let met = [Vec3::new(0.45, 1.6, 0.0), Vec3::new(0.55, 1.6, 0.0)];
    assert!(parted(feet, met).distance(Vec3::NEG_X * 0.1) < 1e-5);
}

/// Running and shoving with its back to the trawler's deckhouse, a body's radius from it.
#[test]
fn no_foot_kicked_up_behind_is_past_a_wall_the_body_stands_at() {
    let sim = aboard("trawler");
    let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
    let walls = Walls {
        surfaces: &surfaces,
        stairs: &Grand::default(),
        laid: &Underfoot::default(),
        pose: &pose,
    };
    let deck = Vec3::new(-7.5, 2.3, 0.0);
    let far = deck + Vec3::new(-2.0, 0.3, 0.0);
    let wall = (far + walls.hold_limb(deck, far, 0.0)).x;
    assert!((-9.4..-7.6).contains(&wall), "a wall behind it: {wall}");
    let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
    let mut kicked = 0.0_f32;
    for (action, speed) in [(PlayerAction::Idle, 5.0), (PlayerAction::Active, 2.0)] {
        let mut player = PlayerState::new(0);
        (player.action, player.vel) = (action, sim::Vec3::new(speed, 0.0, 0.0));
        let past = |held: bool| {
            let mut crowd = Crowd::new(figures.clone(), 1, rules());
            let mut stands = row(1, 0);
            stands[0].entry = Arc::new(player.to_dict());
            stands[0].feet = deck.with_x(wall + 0.4);
            stands[0].held = held;
            let mut most = 0.0_f32;
            for _ in 0..120 {
                crowd.pose_on(&stands, &[], None, 1.0 / 60.0, None, Some(&walls));
                let marks = crowd.kept(0).marks.unwrap();
                let transform = crowd.placed()[0].transform;
                for at in marks.feet.into_iter().chain(marks.shoulders) {
                    most = most.max(wall - transform.transform_point3(at).x);
                }
            }
            most
        };
        kicked = kicked.max(past(false));
        let held = past(true);
        assert!(held < 0.01, "{action:?}: {held} m past");
    }
    assert!(kicked > 0.1, "none would have been: {kicked}");
}

/// The steamer's side by her fore hold, 5 m off her middle, a body's radius from it.
#[test]
fn a_swimmer_at_her_side_has_its_head_hands_and_feet_this_side_of_it() {
    let args = sim::match_args::MatchArgs::parse(&[
        "--ship=steamer".to_owned(),
        "--seed=1".to_owned(),
        "--seats=8".to_owned(),
        format!("--data={}", bots::data_root()),
    ]);
    let config = sim::match_args::RunMatch::chosen_config(&args, &mut Vec::new())
        .expect("a match on the steamer");
    let sim = sim::match_sim::MatchSim::create(&config);
    let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
    let walls = Walls {
        surfaces: &surfaces,
        stairs: &Grand::default(),
        laid: &Underfoot::default(),
        pose: &pose,
    };
    let figures: Vec<Figure> = filed_figures().iter().map(|(_, f)| f.clone()).collect();
    let mut player = PlayerState::new(0);
    player.body = PlayerBody::Swimming;
    player.vel = sim::Vec3::new(0.0, 0.0, 2.0);
    let past = |swims: bool, away: f32| {
        let mut crowd = Crowd::new(figures.clone(), 1, rules());
        let mut stands = row(1, 0);
        stands[0].entry = Arc::new(player.to_dict());
        stands[0].feet = Vec3::new(5.5, -4.85, -5.25);
        stands[0].stands = Quat::from_rotation_y(away * std::f32::consts::FRAC_PI_2);
        stands[0].sea = 1.45;
        stands[0].swims = swims;
        let mut most = [0.0_f32; 3];
        for _ in 0..120 {
            crowd.pose_on(&stands, &[], None, 1.0 / 60.0, None, Some(&walls));
            let marks = crowd.kept(0).marks.unwrap();
            let transform = crowd.placed()[0].transform;
            let past = |at: Vec3| {
                let at = transform.transform_point3(at);
                walls.hold_limb(stands[0].feet, at, 0.0).length()
            };
            most[0] = most[0].max(past(marks.crown()));
            most[1] = most[1].max(past(marks.hands[0]).max(past(marks.hands[1])));
            most[2] = most[2].max(past(marks.feet[0]).max(past(marks.feet[1])));
        }
        most
    };
    let [crown, hands, _] = past(false, -1.0);
    assert!(crown > 0.1 && hands > 0.1, "in her side: {crown}, {hands}");
    let [crown, hands, _] = past(true, -1.0);
    assert!(crown < 0.02 && hands < 0.02, "{crown}, {hands}");
    let [_, _, trailed] = past(false, 1.0);
    assert!(trailed > 0.1, "swum away from her, in her side: {trailed}");
    let [_, _, feet] = past(true, 1.0);
    assert!(feet < 0.02, "{feet}, of {trailed}");
}

/// The steamer's double bottom, as `sim/tests/eye_headroom.rs` crawls it.
#[test]
fn a_figure_crawls_where_the_sim_has_its_body_crawl() {
    let args = sim::match_args::MatchArgs::parse(&[
        "--ship=steamer".to_owned(),
        "--seed=1".to_owned(),
        "--seats=8".to_owned(),
        format!("--data={}", bots::data_root()),
    ]);
    let config = sim::match_args::RunMatch::chosen_config(&args, &mut Vec::new())
        .expect("a match on the steamer");
    let sim = sim::match_sim::MatchSim::create(&config);
    let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
    let walls = Walls {
        surfaces: &surfaces,
        stairs: &Grand::default(),
        laid: &Underfoot::default(),
        pose: &pose,
    };
    let crowd = Crowd::new(vec![small_figure()], 1, (*config.rules).clone());
    let mut stand = row(1, 0).remove(0);
    stand.feet = Vec3::new(1.37, -5.31, -2.63);
    stand.held = true;
    assert!(crowd.crawling(&stand, Some(&walls)));
    assert!(!crowd.crawling(&stand, None), "her surfaces not made yet");
    stand.held = false;
    assert!(!crowd.crawling(&stand, Some(&walls)), "off her decks");

    let above = sim::Vec3::new(1.37, 100.0, -2.63);
    let top = surfaces.height_at(surfaces.landing(above, Surfaces::NONE), above);
    stand.feet = Vec3::new(1.37, top as f32, -2.63);
    stand.held = true;
    assert!(!crowd.crawling(&stand, Some(&walls)), "on her open deck");
}

#[test]
fn a_lying_card_is_turned_for_its_pictures_top_to_run_the_way_asked() {
    // As sprites.wgsl lays a lying card: corner (0, 1/2), its top, turned into t and b.
    let laid = |normal: Vec3, rotation: f32| {
        let mut t = normal.cross(Vec3::Z);
        if t.length_squared() < 1e-6 {
            t = normal.cross(Vec3::X);
        }
        let t = t.normalize();
        let b = normal.cross(t);
        let (sin, cos) = rotation.sin_cos();
        t * -sin + b * cos
    };
    let tilted = Vec3::new(0.1, 1.0, -0.2).normalize();
    for normal in [Vec3::Y, tilted] {
        for degrees in (0..360).step_by(30) {
            let way = Quat::from_axis_angle(normal, (degrees as f32).to_radians())
                * normal.cross(Vec3::X).normalize();
            let top = laid(normal, lying_turn(normal, way));
            assert!(
                top.distance(way) < 1e-4,
                "{normal} {degrees}°: {top} for {way}"
            );
        }
    }
}

#[test]
fn a_seat_holding_bonuses_wears_a_band_of_each_kind_round_its_chest() {
    let mut crowd = Crowd::new(vec![small_figure()], 1, rules());
    let mut state = PlayerState::new(0);
    state.bonuses = vec![0, 2, 2];
    let mut stands = row(1, 0);
    stands[0].feet = Vec3::new(0.5, 0.0, -4.0);
    stands[0].entry = Arc::new(state.to_dict());
    crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
    let charge = &crowd.seats.seat(0).charge;
    let kinds: Vec<i32> = charge.bands().iter().map(|band| band.kind).collect();
    assert_eq!(kinds, [0, 2], "a band a kind");
    let rows = charge.band_rows(0.5);
    assert!(rows[0].0 > rows[1].0, "the next one under the last");
}

#[test]
fn a_charge_held_streams_sparks_round_its_figure_in_the_world() {
    let mut crowd = Crowd::new(vec![small_figure()], 1, rules());
    let mut state = PlayerState::new(0);
    state.action = PlayerAction::Charge;
    state.charge = 60;
    let mut stands = row(1, 0);
    // Standing 4 m before the eye, turned a quarter to port: the sparks go where it stands.
    stands[0].feet = Vec3::new(0.5, 0.0, -4.0);
    stands[0].stands = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    stands[0].entry = Arc::new(state.to_dict());
    let mut sparks = Vec::new();
    for _ in 0..30 {
        crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
        sparks.clear();
        crowd.charge_grains(&mut sparks);
    }
    assert!(!sparks.is_empty(), "a charge held sparks");
    for spark in &sparks {
        assert_eq!(spark.look, SpriteLook::Spark);
        assert!(
            spark.at.distance(Vec3::new(0.5, 1.0, -4.0)) < 2.5,
            "round its figure: {:?}",
            spark.at
        );
        assert!(spark.colour.truncate().max_element() > 0.0);
    }
    crowd.pose(&[], &[], Some(&eye()), 1.0 / 60.0);
    sparks.clear();
    crowd.charge_grains(&mut sparks);
    assert!(sparks.is_empty(), "none off a figure not drawn");
}

#[test]
fn the_crowd_is_whole_near_thinned_further_and_unposed_behind_the_eye() {
    let mut crowd = Crowd::new(vec![small_figure()], 16, rules());
    let stands = row(16, 4);
    crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
    let placed = crowd.placed();
    assert!(
        placed.iter().all(|p| p.seat >= 4),
        "behind the eye: not drawn"
    );
    assert_eq!(
        crowd.posed(),
        placed.len(),
        "the first frame poses each drawn"
    );
    assert_eq!(placed[0].detail, Detail::Near);
    assert!(placed.iter().any(|p| p.detail == Detail::Far));
    // Seat 0 is a hand in a flat cap: the cap has no thinned mesh, so is drawn as it is.
    assert_eq!(
        crowd.parts(0, Detail::Near),
        &[0, 2],
        "the body and its cap"
    );
    assert_eq!(
        crowd.parts(0, Detail::Far),
        &[1, 2],
        "thinned body, its cap"
    );
    assert_eq!(crowd.parts(4, Detail::Near), &[0], "no cap, no bowler");
    assert_eq!(crowd.palette().len(), placed.len() * 3);

    // The next frames pose the near every frame and the thinned in turns.
    crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
    let near = crowd
        .placed()
        .iter()
        .filter(|p| p.detail == Detail::Near)
        .count();
    assert!(crowd.posed() < crowd.placed().len() && crowd.posed() >= near);

    // Without an eye, every seat is whole and posed every frame.
    crowd.pose(&stands, &[], None, 1.0 / 60.0);
    assert_eq!(crowd.placed().len(), 16);
    assert_eq!(crowd.posed(), 16);
}

#[test]
fn a_bend_turns_its_bone_in_the_figures_own_space_about_itself() {
    let mut figure = small_figure();
    figure.skeleton.rest[1].r = Quat::from_rotation_x(0.7);
    let bones = Bones::of(&figure.skeleton);
    let mut posture = Posture::of(&figure.skeleton, &bones, figure.skeleton.rest.clone());
    let before = posture.globals().to_vec();
    let bend = Bend {
        head: Quat::from_rotation_y(0.5),
        ..Bend::default()
    };
    posture.bend(&bend);
    let after = posture.globals().to_vec();
    let turned = |m: &Mat4| m.to_scale_rotation_translation().1;
    let wanted = Quat::from_rotation_y(0.5) * turned(&before[2]);
    assert!(turned(&after[2]).angle_between(wanted) < 1e-4);
    assert!(
        (after[2].w_axis - before[2].w_axis).length() < 1e-5,
        "about itself"
    );
    assert_eq!(after[1], before[1], "its parent left be");

    // None bends nothing.
    let mut still = Posture::of(&figure.skeleton, &bones, figure.skeleton.rest.clone());
    still.bend(&Bend::default());
    assert_eq!(still.pose, figure.skeleton.rest);
}

#[test]
fn a_swimmer_rides_the_swell_the_sea_is_drawn_with() {
    let ocean = shoal_render::OceanSettings::default();
    let waves = ocean.waves();
    for (x, z, t) in [(0.0, 0.0, 0.0), (12.5, -40.0, 3.25), (-300.0, 81.0, 97.0)] {
        let xz = Vec2::new(x, z);
        let drawn = ocean.height_at(xz, t) - ocean.sea_level;
        assert!((swell(&waves, xz, t) - drawn).abs() < 1e-4);
    }
}

#[test]
fn the_figures_near_the_eye_breathe_from_their_mouths() {
    let mut crowd = Crowd::new(vec![small_figure()], 16, rules());
    // No hands, no neck: each stroke where a figure without them takes it.
    assert_eq!(crowd.beats[0], [[0.0, 0.5]; 2]);
    let stands = row(16, 0);
    crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
    let bodies = crowd.bodies();
    let range = people_fx::WATER_RANGE.max(people_fx::BREATH_RANGE);
    let near = crowd
        .placed()
        .iter()
        .filter(|p| eye().position.distance(p.transform.w_axis.truncate()) <= range)
        .count();
    assert!(
        near > 0 && bodies.len() == near,
        "{} of {near}",
        bodies.len()
    );
    for body in bodies {
        assert!(body.distance <= range);
        // Its head stands 1.6 over its feet; it faces her bow, +X.
        assert!((1.3..1.8).contains(&body.mouth.y), "{:?}", body.mouth);
        assert!(body.mouth.x > 0.05 && body.breathes.x > 0.5, "{body:?}");
        assert!(!body.afloat());
    }

    // Their breath, stepped a while, is drawn where they stand.
    let mut fx = PeopleFx::new(1);
    for _ in 0..600 {
        crowd.pose(&stands, &[], Some(&eye()), 1.0 / 60.0);
        fx.step(crowd.bodies(), None, 1.0 / 60.0, 1.0 / 60.0);
    }
    let mut sprites = Vec::new();
    fx.sprites(&mut sprites);
    assert!(!sprites.is_empty());
    assert!(sprites.iter().all(|s| s.at.z < 0.0 && s.at.y > 1.0));
}

#[test]
fn a_seat_not_stood_is_not_drawn() {
    let mut crowd = Crowd::new(vec![small_figure()], 4, rules());
    let mut stands = row(4, 0);
    stands.remove(2);
    crowd.pose(&stands, &[], Some(&eye()), 0.016);
    assert!(crowd.placed().iter().all(|p| p.seat != 2));
    assert_eq!(crowd.placed().len(), 3);
}

#[test]
fn the_crowd_poses_the_same_every_time() {
    let run = |pool: Option<&JobPool>| {
        let mut crowd = Crowd::new(vec![small_figure()], 24, rules());
        let stands = row(24, 6);
        let mut seen = Vec::new();
        for frame in 0..10 {
            let seconds = 0.013 + frame as f32 * 0.001;
            crowd.pose_on(&stands, &[], Some(&eye()), seconds, pool, None);
            seen.push((
                crowd.placed().to_vec(),
                crowd.palette().to_vec(),
                crowd.bodies().to_vec(),
                crowd.posed(),
            ));
        }
        seen
    };
    let serial = run(None);
    assert_eq!(serial, run(None));
    // Posed side by side on a pool (ADR 0044), the same.
    assert_eq!(serial, run(Some(&JobPool::new(5))));
}

#[test]
fn a_face_moves_its_body_by_its_shapes() {
    let mut part = small_figure().parts.remove(0);
    let look = FigureLook::new(0);
    let taken = figure_look::FACES
        .iter()
        .flat_map(|g| g.iter())
        .find(|shape| look.face(shape) > 0.0)
        .expect("seat 0 takes a face");
    part.morphs.push(shoal_asset::figure::MorphTarget {
        name: (*taken).to_owned(),
        default_weight: 0.0,
        vertices: vec![1],
        positions: vec![[0.0, 0.1, 0.0]],
        normals: Vec::new(),
    });
    let faced = faced(&part, &look).unwrap();
    assert_eq!(faced[0].base.pos, [0.0, 0.0, 0.0]);
    let moved = 0.1 * figure_look::FACE_WEIGHT;
    assert!((faced[1].base.pos[1] - moved).abs() < 1e-6);
    part.morphs[0].name = "NoSuchShape".into();
    assert!(crate::worn_parts::faced(&part, &look).is_none());
}

#[test]
fn each_seat_is_in_its_own_skin() {
    let sets: Vec<String> = ["young", "middle", "old", "w_young", "w_middle", "w_old"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    for seat in 0..16 {
        let look = FigureLook::new(seat);
        let set = skin_set(&sets, &look).unwrap();
        assert_eq!(set.starts_with("w_"), look.is_woman, "seat {seat}");
    }
    assert!(skin_set(&[], &FigureLook::new(0)).is_none());
}

/// Readied side by side, to the byte as in turn.
#[test]
fn the_figures_are_readied_once_as_they_are_in_turn() {
    let readied = readied_figures();
    assert!(Arc::ptr_eq(&readied, &readied_figures()), "once");
    let in_turn = super::figures::figure_library()
        .figures
        .into_iter()
        .map(|baked| {
            let mut figure = baked.figure;
            ready_figure(&mut figure);
            figure
        });
    let mut figures = 0;
    for (beside, in_turn) in readied.iter().zip(in_turn) {
        assert_eq!(beside.parts.len(), in_turn.parts.len());
        for (a, b) in beside.parts.iter().zip(&in_turn.parts) {
            let corners: (&[u8], &[u8]) = (
                bytemuck::cast_slice(&a.vertices),
                bytemuck::cast_slice(&b.vertices),
            );
            assert!(a.name == b.name && a.indices == b.indices, "{}", a.name);
            assert!(corners.0 == corners.1, "{}'s corners", a.name);
        }
        figures += 1;
    }
    assert_eq!(figures, readied.len());
    assert_eq!(figures, figure_look::FIGURES.len());
}

#[test]
#[ignore = "a benchmark: --ignored --nocapture"]
fn crowd_posing_bench() {
    let (library, _) = load_or_bake_figures(
        &figure_paths(),
        &default_cache_dir(),
        BakeOptions::default(),
    )
    .unwrap();
    let figures: Vec<Figure> = library
        .figures
        .into_iter()
        .map(|f| {
            let mut figure = f.figure;
            crate::straps::lay_braces(&mut figure);
            figure
        })
        .collect();
    let seats = 128;
    // A crowd on a deck 60 m by 24 m, a seat every 1.25 m or so, the eye at one end.
    let mut stands = Vec::new();
    for seat in 0..seats {
        let mut state = PlayerState::new(seat as i32);
        state.vel = sim::Vec3::new(if seat % 3 == 0 { 4.0 } else { 1.2 }, 0.0, 0.0);
        stands.push(Stand {
            seat,
            piece: Mat4::IDENTITY,
            feet: Vec3::new(
                -30.0 + (seat % 16) as f32 * 4.0,
                0.0,
                -12.0 + (seat / 16) as f32 * 3.0,
            ),
            stands: Quat::from_rotation_y(seat as f32),
            entry: Arc::new(state.to_dict()),
            sea: 0.6,
            inside: false,
            up: Vec3::Y,
            held: false,
            swims: false,
            own: false,
            ring: None,
            climbs: None,
        });
    }
    let frames = 240;
    let pool = JobPool::new(std::thread::available_parallelism().map_or(4, |n| n.get()));
    let run = |eye: Option<Eye>, old: bool, pool: Option<&JobPool>| {
        let mut crowd = Crowd::new(figures.clone(), seats, rules());
        let mut joints = Vec::new();
        let mut palette = Vec::new();
        let (mut pose, mut blended) = (Vec::new(), Vec::new());
        let started = std::time::Instant::now();
        let (mut posed, mut triangles, mut drawn) = (0, 0, 0);
        for _ in 0..frames {
            if old {
                // The posing as it was: every seat whole, a palette allocated each figure.
                palette.clear();
                for stand in &stands {
                    let frame = crowd.seats.show(
                        stand.seat,
                        Footing {
                            feet: stand.feet,
                            stands: stand.stands,
                            crawling: false,
                            sea: stand.sea,
                        },
                        &stand.entry,
                        &Around::default(),
                        1.0 / 60.0,
                    );
                    let figure = &crowd.figures[crowd.figure_of(stand.seat)];
                    blend(figure, &frame.clips, &mut pose, &mut blended);
                    figure.skeleton.palette(&blended, &mut joints);
                    palette.extend_from_slice(&joints);
                }
                posed += seats;
                drawn += seats;
                triangles += stands
                    .iter()
                    .map(|s| {
                        let figure = &crowd.figures[crowd.figure_of(s.seat)];
                        crowd
                            .parts(s.seat, Detail::Near)
                            .iter()
                            .map(|&p| figure.parts[p].indices.len() / 3)
                            .sum::<usize>()
                    })
                    .sum::<usize>();
            } else {
                crowd.pose_on(&stands, &[], eye.as_ref(), 1.0 / 60.0, pool, None);
                posed += crowd.posed();
                drawn += crowd.placed().len();
                triangles += crowd.triangles();
            }
        }
        let per = started.elapsed().as_secs_f64() * 1e3 / frames as f64;
        (per, posed / frames, drawn / frames, triangles / frames)
    };
    let report = |name: &str, (ms, posed, drawn, triangles): (f64, usize, usize, usize)| {
        println!(
            "{name:<34} {ms:6.3} ms/frame, {posed:3} posed, {drawn:3} drawn, {:.2}M triangles",
            triangles as f64 / 1e6
        );
    };
    let along = Eye::new(
        Vec3::new(-34.0, 1.6, 0.0),
        Vec3::X,
        70f32.to_radians(),
        16.0 / 9.0,
    );
    let amid = Eye::new(
        Vec3::new(0.0, 1.6, 0.0),
        Vec3::X,
        70f32.to_radians(),
        16.0 / 9.0,
    );
    let crowd = Crowd::new(figures.clone(), 1, rules());
    for (figure, beats) in crowd.figures.iter().zip(&crowd.beats) {
        let bones = Bones::of(&figure.skeleton);
        println!(
            "strokes: swim {:?}, tread {:?} (hands {:?}, neck {:?}, head {:?})",
            beats[0], beats[1], bones.hands, bones.neck, bones.head
        );
    }
    report("before: every seat whole", run(None, true, None));
    report("all whole, palette kept", run(None, false, None));
    report("LOD, eye at the crowd's end", run(Some(along), false, None));
    report("LOD, eye amid the crowd", run(Some(amid), false, None));
    report("all whole, on a pool", run(None, false, Some(&pool)));
    report(
        "LOD, crowd's end, on a pool",
        run(Some(along), false, Some(&pool)),
    );
    report("LOD, amid, on a pool", run(Some(amid), false, Some(&pool)));
}

#[test]
fn a_body_the_eye_stands_inside_is_not_stood() {
    use crate::match_loop::MatchLoop;
    use crate::wish::Wish;
    use sim::match_args::{MatchArgs, RunMatch};
    let args = MatchArgs::parse(&[
        "--ship=trawler".to_owned(),
        "--seed=1701".to_owned(),
        "--seats=4".to_owned(),
        format!("--data={}", bots::data_root()),
    ]);
    let mut problems = Vec::new();
    let config = RunMatch::chosen_config(&args, &mut problems).expect("a match");
    let runner = bots::bots_only(&config, None);
    let game = MatchLoop::of(
        runner,
        0,
        Arc::new(std::sync::Mutex::new(Wish::default())),
        None,
    );
    let (then, now) = (&game.then, &game.now);
    let stands_in = |then, now, eye: Option<Vec3>| {
        let between = Between {
            then,
            now,
            alpha: 1.0,
        };
        stands(between, &config.rules, 4, Some(0), &[], eye, None).0
    };
    let all = |eye: Option<Vec3>| stands_in(then, now, eye);

    // Up on end, its head is over its feet and not square to her deck.
    let schedule = config.schedule();
    let steep = (0..schedule.end_tick()).find(|&tick| schedule.pose_at(tick).slope_deg() > 25.0);
    let mut sloped = now.clone();
    sloped.pose = schedule.pose_at(steep.expect("she goes down steep"));
    let (at, turn) = view::place(&sloped, &sloped, now.seats[2].piece, 1.0);
    let (feet, _) = view::seat_between(&sloped, &sloped, 2, 1.0);
    let head = view::matrix(at, turn).transform_point3(feet.as_vec3()) + Vec3::Y * 1.6;
    let kept = stands_in(&sloped, &sloped, Some(head));
    assert!(
        kept.iter().all(|stand| stand.seat != 2),
        "nor an eye in its head on a slope"
    );

    let stood = |eye: Option<Vec3>| -> Vec<usize> {
        let others = all(eye).into_iter().filter(|stand| !stand.own);
        others.map(|stand| stand.seat).collect()
    };
    assert_eq!(stood(None), vec![1, 2, 3], "all but the seat looked out of");
    let own: Vec<usize> = (all(None).iter().filter(|stand| stand.own))
        .map(|stand| stand.seat)
        .collect();
    assert_eq!(own, vec![0], "which stands for her mirrors alone");
    let (at, turn) = view::place(then, now, now.seats[2].piece, 1.0);
    let (feet, _) = view::seat_between(then, now, 2, 1.0);
    let chest = view::matrix(at, turn).transform_point3(feet.as_vec3()) + Vec3::Y * 1.2;
    assert_eq!(
        stood(Some(chest)),
        vec![1, 3],
        "an eye in seat 2's chest stands it not, whoever's eyes the view is in"
    );
    assert_eq!(stood(Some(chest + Vec3::Y * 40.0)), vec![1, 2, 3]);
}

#[test]
fn a_body_and_its_head_ride_a_step_and_a_throw_in_their_pieces_space() {
    use crate::match_loop::MatchLoop;
    use crate::wish::Wish;
    use sim::match_args::{MatchArgs, RunMatch};
    let args = MatchArgs::parse(&[
        "--ship=trawler".to_owned(),
        "--seed=1701".to_owned(),
        "--seats=4".to_owned(),
        format!("--data={}", bots::data_root()),
    ]);
    let mut problems = Vec::new();
    let config = RunMatch::chosen_config(&args, &mut problems).expect("a match");
    let wish = Arc::new(std::sync::Mutex::new(Wish::default()));
    let game = MatchLoop::of(bots::bots_only(&config, None), 0, wish, None);
    let between = Between {
        then: &game.then,
        now: &game.now,
        alpha: 1.0,
    };
    let (was, heads_were) = stands(between, &config.rules, 4, None, &[], None, None);
    let (mut now, mut heads) = stands(between, &config.rules, 4, None, &[], None, None);
    let side = Vec3::new(0.3, 0.0, -0.1);
    let lifts = [Vec3::ZERO, Vec3::Y * 0.2, Vec3::ZERO, side];
    ride_steps(&mut now, &mut heads, &lifts);
    for (seat, lift) in lifts.into_iter().enumerate() {
        let moved = now[seat].feet - was[seat].feet;
        assert!((moved - lift).length() < 1e-6, "seat {seat}: {moved}");
        let world = was[seat].piece.transform_vector3(lift);
        let head = heads[seat].at - heads_were[seat].at;
        assert!((head - world).length() < 1e-5, "seat {seat}'s head: {head}");
    }
}

#[test]
fn a_hard_blow_bends_no_back_further_than_one_goes() {
    let (library, _) = load_or_bake_figures(
        &figure_paths(),
        &default_cache_dir(),
        BakeOptions::default(),
    )
    .unwrap();
    // Twice a plain shove's recoil, over the clip that throws a back by itself.
    let blow = Bend {
        spine: Quat::from_rotation_x(-36f32.to_radians()),
        ..Bend::default()
    };
    for figure in library.figures.iter().map(|f| &f.figure) {
        let skeleton = &figure.skeleton;
        let bones = Bones::of(skeleton);
        let thrown = |figure_move: FigureMove, bend: &Bend, held: Option<f32>| {
            let clip = figure.clip(figure_move.name()).expect("a clip a move");
            let mut most = [f32::MIN; 2];
            for step in 0..12 {
                let mut pose = skeleton.rest.clone();
                clip.sample(clip.duration * step as f32 / 12.0, true, &mut pose);
                let mut posture = Posture::of(skeleton, &bones, pose);
                posture.bend(bend);
                if let Some(leans) = held {
                    posture.hold_back(Quat::from_rotation_x(leans.to_radians()) * Vec3::Y);
                }
                let marks = posture.marks();
                let back = figure_sway::thrown_back(marks.neck - marks.hips);
                let head = figure_sway::thrown_back(marks.crown() - marks.neck);
                most = [
                    most[0].max(back.to_degrees()),
                    most[1].max(head.to_degrees()),
                ];
            }
            most
        };
        let free = thrown(FigureMove::Stagger, &blow, None);
        assert!(free[0] > 50.0 && free[1] > 50.0, "folded: {free:?}");
        // Off upright, the whole figure's lean and its own throw together.
        for leans in [0.0, 14.0] {
            let held = thrown(FigureMove::Stagger, &blow, Some(leans));
            let off = held.map(|own| own + leans);
            assert!((20.0..29.0).contains(&off[0]), "{leans}: back {off:?}");
            assert!((22.0..41.0).contains(&off[1]), "{leans}: head {off:?}");
        }
        let still = Bend::default();
        let run = [None, Some(0.0), Some(-14.0)].map(|h| thrown(FigureMove::Run, &still, h));
        assert_eq!(run[0], run[1], "bent forward, as its clip has it");
        assert_eq!(run[0], run[2], "nor less for leaning ahead");
    }
}

#[test]
fn no_womans_boot_is_kicked_out_through_her_skirt() {
    let (library, _) = load_or_bake_figures(
        &figure_paths(),
        &default_cache_dir(),
        BakeOptions::default(),
    )
    .unwrap();
    for figure in library.figures.iter().map(|f| &f.figure) {
        let skeleton = &figure.skeleton;
        let bones = Bones::of(skeleton);
        let Some((skirt, legs)) = &bones.skirt else {
            continue;
        };
        let mut globals = Vec::new();
        globals_into(skeleton, &skeleton.rest, &mut globals);
        let ankle = |globals: &[Mat4], leg: usize| globals[legs[leg * 3 + 2]].w_axis.y;
        let sole = ankle(&globals, 0).min(ankle(&globals, 1));
        for (figure_move, floored) in FigureMove::ALL
            .into_iter()
            .flat_map(|it| [(it, false), (it, true)])
        {
            // Lying along the water or the floor, her skirt hangs along her.
            let lies = matches!(
                figure_move,
                FigureMove::Swim | FigureMove::Tread | FigureMove::Crawl
            );
            // Never made with a floor under it (`Stand::held`).
            let aloft = matches!(
                figure_move,
                FigureMove::Jump | FigureMove::Fall | FigureMove::Climb
            );
            let skipped = lies || (floored && aloft);
            let Some(clip) = figure.clip(figure_move.name()).filter(|_| !skipped) else {
                continue;
            };
            let mut worst = 0.0f32;
            for step in 0..16 {
                let mut pose = skeleton.rest.clone();
                clip.sample(clip.duration * step as f32 / 16.0, true, &mut pose);
                let mut posture = Posture::of(skeleton, &bones, pose);
                let planted = |posture: &mut Posture| {
                    let floor = |_| floored.then_some(0.0);
                    posture.plant_feet(Mat4::IDENTITY, Vec3::Z, floor, drawn_in(Vec3::ZERO));
                };
                planted(&mut posture);
                posture.hang_skirt(Mat4::IDENTITY, false, planted);
                let globals = posture.globals();
                let low = ankle(globals, 0).min(ankle(globals, 1)) - sole;
                assert!(
                    !floored || low > -0.01,
                    "{}: {low} m under her floor",
                    figure_move.name()
                );
                let at = |node: usize| globals[node].w_axis.truncate();
                let origin = at(skirt[0].0);
                let hems: Vec<Vec3> = skirt.iter().map(|&(_, hem)| at(hem) - origin).collect();
                let low = hems.iter().map(|hem| -hem.y).sum::<f32>() / hems.len() as f32;
                let calf = |leg: usize, share: f32| {
                    at(legs[leg * 3 + 1]).lerp(at(legs[leg * 3 + 2]), share) - origin
                };
                for step in 0..10 {
                    let point = calf(step % 2, 0.4 + (step / 2) as f32 * 0.15);
                    let down = -point.y / low;
                    if !(0.2..1.0).contains(&down) {
                        continue;
                    }
                    // The cloth between two hems is straight: the least of what they hold it to.
                    let off = Vec2::new(point.x, point.z);
                    let cloth = (0..hems.len())
                        .map(|k| {
                            let ends = [k, (k + 1) % hems.len()].map(|k| hems[k]);
                            let [a, b] = ends.map(|hem| Vec2::new(hem.x, hem.z));
                            let side = (b - a).perp().normalize_or_zero();
                            let side = side * side.dot(a).signum();
                            side.dot(off) - (0.16 + (side.dot(a) - 0.16) * down)
                        })
                        .fold(f32::MIN, f32::max);
                    worst = worst.max(cloth + 0.05);
                }
            }
            // Squatting, her knees are as high as her hips, where no cone of cloth goes round.
            let squats = floored && figure_move == FigureMove::Land;
            assert!(
                worst < if squats { 0.155 } else { 0.05 },
                "{}, on a floor {floored}: a calf's middle {worst:.3} m by her skirt's cloth",
                figure_move.name()
            );
        }
    }
}

#[test]
fn a_womans_skirt_hangs_down_the_world_as_she_leans() {
    let (library, _) = load_or_bake_figures(
        &figure_paths(),
        &default_cache_dir(),
        BakeOptions::default(),
    )
    .unwrap();
    let mut skirted = 0;
    for figure in library.figures.iter().map(|f| &f.figure) {
        let skeleton = &figure.skeleton;
        let bones = Bones::of(skeleton);
        let Some((skirt, _)) = &bones.skirt else {
            continue;
        };
        skirted += 1;
        // Leaning 30° to her side, as on a heeled deck.
        let world = Mat4::from_rotation_z(30f32.to_radians());
        let mut posture = Posture::of(skeleton, &bones, skeleton.rest.clone());
        let hangs = |globals: &[Mat4]| -> f32 {
            let at = |node: usize| world.transform_point3(globals[node].w_axis.truncate());
            let origin = at(skirt[0].0);
            let mean: Vec3 = skirt.iter().map(|&(_, hem)| at(hem) - origin).sum();
            mean.normalize().dot(Vec3::NEG_Y)
        };
        let leaning = hangs(posture.globals());
        posture.hang_skirt(world, false, |_| ());
        let globals = posture.globals();
        let hung = hangs(globals);
        // Down the world, drawn after her legs (which lean with her) by at most MOVE.
        assert!(
            hung > leaning + 0.03,
            "her skirt hangs down the world: {leaning:.3} leaning, {hung:.3} hung"
        );
        let scale = (world * globals[skirt[0].0]).y_axis.truncate().length();
        assert!((0.5..2.0).contains(&scale), "her skirt's scale {scale}");
    }
    assert_eq!(skirted, 3, "the three women's builds wear skirts");
}
