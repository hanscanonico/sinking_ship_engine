//! The tips for new players: each in its turn, until done, the urgent ones before any.

use std::sync::Arc;

use shell::lessons::{Lesson, Lessons, ALL, PRAISE, STANDS};
use shell::{KeyWords, Language, Seats, Words};
use sim::brawl_rules::BrawlRules;
use sim::match_args::RunMatch;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::ticks::Ticks;
use sim::Vec3;

const COUNTDOWN: i32 = 90;

#[derive(Clone)]
struct Me {
    pos: Vec3,
    walking: bool,
    jumped: bool,
    action: PlayerAction,
    bracing: bool,
    bonuses: Vec<i32>,
    body: PlayerBody,
    soak: f64,
    out: bool,
}

struct Played {
    lessons: Lessons,
    learned: u32,
    rules: BrawlRules,
    tick: i32,
    me: Me,
}

impl Played {
    fn new(learned: u32) -> Played {
        Played {
            lessons: Lessons::default(),
            learned,
            rules: BrawlRules {
                soak_dries: 40.0,
                ..BrawlRules::default()
            },
            tick: 0,
            me: Me {
                pos: Vec3::ZERO,
                walking: false,
                jumped: false,
                action: PlayerAction::Idle,
                bracing: false,
                bonuses: Vec::new(),
                body: PlayerBody::Grounded,
                soak: 0.0,
                out: false,
            },
        }
    }

    fn snapshot(&self) -> Snapshot {
        let me = &self.me;
        let step = i32::from(me.walking) * 100;
        let mut seat = Snapshot::default();
        seat.insert("out".into(), SnapValue::Bool(me.out));
        seat.insert("pos".into(), SnapValue::Vec3(me.pos));
        seat.insert("jumped".into(), SnapValue::Bool(me.jumped));
        seat.insert("action".into(), SnapValue::Int(me.action as i32));
        seat.insert("bracing".into(), SnapValue::Bool(me.bracing));
        seat.insert(
            "bonuses".into(),
            SnapValue::Ints(Arc::new(me.bonuses.clone())),
        );
        seat.insert("state".into(), SnapValue::Int(me.body as i32));
        seat.insert("soak".into(), SnapValue::Double(me.soak));
        seat.insert(
            "last_input".into(),
            SnapValue::Ints(Arc::new(vec![step, 0, 0, 0])),
        );
        let mut snapshot = Snapshot::default();
        snapshot.insert("tick".into(), SnapValue::Int(self.tick));
        snapshot.insert(
            "seats".into(),
            SnapValue::Records(Arc::new(vec![Arc::new(seat)])),
        );
        snapshot.insert("props".into(), SnapValue::Records(Arc::new(Vec::new())));
        snapshot
    }

    fn run(&mut self, seconds: f64) {
        for _ in 0..Ticks::from_seconds(seconds) {
            self.tick += 1;
            if self.me.walking {
                self.me.pos.x += 5.0 / 30.0;
            }
            let snapshot = self.snapshot();
            self.lessons
                .see(&mut self.learned, &snapshot, 0, COUNTDOWN, &self.rules);
        }
    }

    fn up(&self) -> Option<(Lesson, bool)> {
        self.lessons.up()
    }
}

#[test]
fn each_lesson_stands_until_done_then_the_next_comes() {
    let mut played = Played::new(0);
    played.run(2.9);
    assert_eq!(played.up(), None, "not in the countdown");
    played.run(0.2);
    assert_eq!(played.up(), Some((Lesson::Walk, false)));
    played.me.walking = true;
    played.run(0.8);
    assert_eq!(played.up(), Some((Lesson::Walk, true)));
    played.me.walking = false;
    played.run(PRAISE);
    assert_eq!(played.up(), Some((Lesson::Jump, false)));
    played.me.jumped = true;
    played.run(0.1);
    played.me.jumped = false;
    played.run(PRAISE);
    assert_eq!(played.up(), Some((Lesson::Shove, false)));
    played.me.action = PlayerAction::Active;
    played.run(0.1);
    played.me.action = PlayerAction::Idle;
    played.run(PRAISE);
    assert_eq!(played.up(), Some((Lesson::Charge, false)));
    played.me.action = PlayerAction::Charge;
    played.run(0.5);
    assert_eq!(
        played.up(),
        Some((Lesson::Charge, false)),
        "held, not let go"
    );
    played.me.action = PlayerAction::Active;
    played.run(PRAISE + 0.1);
    played.me.action = PlayerAction::Idle;
    assert_eq!(played.up(), Some((Lesson::Brace, false)));
    played.me.bracing = true;
    played.run(0.5 + PRAISE);
    assert_eq!(played.up(), Some((Lesson::Grab, false)));
    played.me.bonuses = vec![3];
    played.run(0.1 + PRAISE);
    assert_eq!(played.up(), None);
    assert_eq!(
        played.learned,
        ALL & !Lesson::Swim.bit() & !Lesson::Climb.bit()
    );
}

#[test]
fn what_is_done_unasked_is_never_asked() {
    let mut played = Played::new(0);
    played.run(3.1);
    played.me.jumped = true;
    played.me.action = PlayerAction::Active;
    played.run(0.1);
    assert_eq!(played.up(), Some((Lesson::Walk, false)));
    played.me.jumped = false;
    played.me.action = PlayerAction::Idle;
    played.me.walking = true;
    played.run(0.8 + PRAISE);
    assert_eq!(played.up(), Some((Lesson::Charge, false)));
}

#[test]
fn one_left_undone_gives_way_and_comes_back_in_the_next_match() {
    let mut played = Played::new(0);
    played.run(3.1 + STANDS);
    assert_eq!(played.up(), Some((Lesson::Jump, false)));
    played.run(STANDS * 6.0);
    assert_eq!(played.up(), None, "each had its turn");
    assert_eq!(played.learned, 0);
    played.tick = 0;
    played.run(3.1);
    assert_eq!(played.up(), Some((Lesson::Walk, false)));
}

#[test]
fn the_water_comes_first() {
    let mut played = Played::new(0);
    played.run(3.1);
    played.me.body = PlayerBody::Swimming;
    played.me.soak = 1.0;
    played.run(0.1);
    assert_eq!(played.up(), Some((Lesson::Swim, false)));
    played.me.body = PlayerBody::Airborne;
    played.run(0.2);
    played.me.body = PlayerBody::Grounded;
    played.run(0.1);
    assert_eq!(played.up(), Some((Lesson::Swim, true)));
    played.run(PRAISE);
    assert_eq!(played.up(), Some((Lesson::Climb, false)));
    played.me.pos.y += 2.1;
    played.run(0.1);
    assert_eq!(played.up(), Some((Lesson::Climb, true)));
    played.run(PRAISE);
    assert_eq!(played.up(), Some((Lesson::Walk, false)), "where it was");
    played.me.out = true;
    played.run(0.1);
    assert_eq!(played.up(), None, "nothing to do once out");
}

#[test]
fn all_learned_nothing_is_said() {
    let mut played = Played::new(ALL);
    played.me.body = PlayerBody::Swimming;
    played.run(10.0);
    assert_eq!(played.up(), None);
}

#[test]
fn a_bot_s_match_teaches_it_most_of_them() {
    let config = bots::config("steamer", 1701, 8);
    let mut runner = RunMatch::bots_only(&config);
    let (mut lessons, mut learned) = (Lessons::default(), 0);
    while !runner.is_over() && runner.tick() < Ticks::from_seconds(180.0) {
        runner.step();
        let snapshot = runner.snapshot.clone();
        lessons.see(
            &mut learned,
            &snapshot,
            0,
            config.countdown_ticks,
            &config.rules,
        );
    }
    for lesson in [Lesson::Walk, Lesson::Shove] {
        assert!(learned & lesson.bit() != 0, "{lesson:?} in {learned:#b}");
    }
}

#[test]
fn a_lesson_names_the_keys_bound() {
    let lang = Language::english();
    let keys = KeyWords::keyboard(&lang);
    let seats = Seats::offline();
    let words = Words::new(&lang, &keys, &seats);
    assert_eq!(
        words.lesson(Lesson::Walk),
        "WASD to walk, the mouse to look around"
    );
    assert_eq!(
        words.lesson(Lesson::Charge),
        "Hold Left click, then let go, to shove harder"
    );
}
