use glam::Vec3;
use sound::captions::{side, words, Caption, Captions, Side, MOST, STAYS};
use sound::CueKind;
use std::f32::consts::{FRAC_PI_2, PI};

const EARS: Vec3 = Vec3::new(0.0, 10.0, 0.0);
const AHEAD: Vec3 = Vec3::NEG_Z;

fn around(at: Vec3, forward: Vec3) -> f32 {
    match side(EARS, forward, EARS + at) {
        Side::Around(angle) => angle,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_sound_is_told_by_where_it_lies_from_the_way_faced() {
    assert!(around(Vec3::new(0.0, 0.0, -5.0), AHEAD).abs() < 1e-6);
    assert!((around(Vec3::new(5.0, 0.0, 0.0), AHEAD) - FRAC_PI_2).abs() < 1e-6);
    assert!((around(Vec3::new(-5.0, 0.0, 0.0), AHEAD) + FRAC_PI_2).abs() < 1e-6);
    assert!((around(Vec3::new(0.0, 0.0, 5.0), AHEAD).abs() - PI).abs() < 1e-6);
    // Faced about, what was to the right is to the left; looking down changes nothing.
    assert!((around(Vec3::new(5.0, 0.0, 0.0), Vec3::Z) + FRAC_PI_2).abs() < 1e-6);
    let down = Vec3::new(0.0, -0.9, -0.1);
    assert!((around(Vec3::new(5.0, 0.0, 0.0), down) - FRAC_PI_2).abs() < 1e-6);
    assert_eq!(
        side(EARS, AHEAD, EARS + Vec3::new(0.5, 0.2, 0.5)),
        Side::Here
    );
    assert_eq!(
        side(EARS, AHEAD, EARS + Vec3::new(1.0, 4.0, 0.0)),
        Side::Above
    );
    assert_eq!(
        side(EARS, AHEAD, EARS + Vec3::new(1.0, -4.0, 0.0)),
        Side::Below
    );
    // A neighbour's feet, a pace off to the right, are not below.
    let feet = side(EARS, AHEAD, EARS + Vec3::new(0.8, -1.6, 0.0));
    assert!(matches!(feet, Side::Around(a) if (a - FRAC_PI_2).abs() < 1e-6));
}

#[test]
fn only_what_carries_to_the_ears_is_told() {
    let mut captions = Captions::default();
    let steps = |m: f32| EARS + Vec3::new(m, 0.0, 0.0);
    captions.hear(CueKind::Footstep, steps(12.0), EARS, 1.0);
    captions.hear(CueKind::Grunt, steps(2.0), EARS, 1.0);
    // Through her walls a step carries less far: 4 m in the open, 2 m at a quarter.
    captions.hear(CueKind::Footstep, steps(3.0), EARS, 0.25);
    assert!(captions.shown(EARS, AHEAD).is_empty());
    captions.hear(CueKind::Footstep, steps(3.0), EARS, 1.0);
    captions.hear(CueKind::Groan, steps(200.0), EARS, 0.1);
    let told: Vec<&str> = captions
        .shown(EARS, AHEAD)
        .iter()
        .map(|c| c.words)
        .collect();
    assert_eq!(told, ["Footsteps", "Her hull groans"]);
}

#[test]
fn a_kind_keeps_one_line_on_the_nearest_of_it() {
    let mut captions = Captions::default();
    let right = EARS + Vec3::new(2.0, 0.0, 0.0);
    let left = EARS + Vec3::new(-3.5, 0.0, 0.0);
    captions.hear(CueKind::Footstep, right, EARS, 1.0);
    captions.pass(0.1);
    captions.hear(CueKind::Footstep, left, EARS, 1.0);
    let shown = captions.shown(EARS, AHEAD);
    assert_eq!(shown.len(), 1);
    assert!(
        matches!(shown[0].side, Side::Around(a) if a > 0.0),
        "still the nearer"
    );
    // The nearer gone quiet, the line turns to the one still heard.
    captions.pass(0.6);
    captions.hear(CueKind::Footstep, left, EARS, 1.0);
    let shown = captions.shown(EARS, AHEAD);
    assert!(matches!(shown[0].side, Side::Around(a) if a < 0.0));
    // Turned about, the same sound is on the other side.
    let shown = captions.shown(EARS, Vec3::Z);
    assert!(matches!(shown[0].side, Side::Around(a) if a > 0.0));
}

#[test]
fn what_the_eyes_tell_is_told_only_from_out_of_sight() {
    let mut captions = Captions::default();
    let ahead = EARS + Vec3::new(0.5, 0.0, -3.0);
    captions.hear(CueKind::Footstep, ahead, EARS, 1.0);
    captions.hear(CueKind::Glass, ahead, EARS, 1.0);
    let told = |forward| -> Vec<&str> {
        let shown = captions.shown(EARS, forward);
        shown.iter().map(|c| c.words).collect()
    };
    assert_eq!(told(AHEAD), ["Glass breaks"], "the walker is in view");
    assert_eq!(told(Vec3::Z), ["Footsteps", "Glass breaks"], "behind now");
    assert_eq!(
        told(Vec3::X),
        ["Footsteps", "Glass breaks"],
        "off to the left"
    );
}

#[test]
fn a_line_goes_a_while_after_its_sound_and_the_stalest_gives_way() {
    let mut captions = Captions::default();
    let at = EARS + Vec3::new(3.0, 0.0, 0.0);
    captions.hear(CueKind::Glass, at, EARS, 1.0);
    assert_eq!(
        captions.shown(EARS, AHEAD),
        [Caption {
            words: "Glass breaks",
            side: Side::Around(FRAC_PI_2),
            shows: 1.0
        }]
    );
    captions.pass(STAYS as f32 - 0.3);
    let going = captions.shown(EARS, AHEAD)[0].shows;
    assert!((0.4..0.6).contains(&going), "{going}");
    captions.pass(0.4);
    assert!(captions.shown(EARS, AHEAD).is_empty());

    let kinds = [
        CueKind::Glass,
        CueKind::Splash,
        CueKind::Thud,
        CueKind::Scrape,
        CueKind::Flood,
    ];
    for kind in kinds {
        captions.hear(kind, at, EARS, 1.0);
        captions.pass(0.1);
    }
    let told: Vec<&str> = captions
        .shown(EARS, AHEAD)
        .iter()
        .map(|c| c.words)
        .collect();
    assert_eq!(told.len(), MOST);
    assert!(!told.contains(&"Glass breaks") && told.contains(&"Water rushes in"));
}

#[test]
fn what_is_told_is_what_a_player_must_know() {
    let told = CueKind::ALL.iter().filter(|k| words(**k).is_some()).count();
    assert_eq!(told, 20);
    for silent in [
        CueKind::Hum,
        CueKind::Impact,
        CueKind::Creak,
        CueKind::WinSting,
    ] {
        assert_eq!(words(silent), None);
    }
}
