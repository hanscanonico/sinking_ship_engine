//! MatchSim held to the Godot game's (`tests/golden/match_sim.txt`, from the C#
//! `MatchSimGoldenTests` by `tools/cs_goldens.py`): scripted seats, steamer brawls, the default
//! match. After a tick within a 32-bit float's rounding; later, strays to the C#'s count.

use crate::common;

use std::sync::Arc;

use common::{golden_text, matches, sims};
use indexmap::IndexMap;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::match_state::MatchState;
use sim::match_transcript::MatchTranscript;
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::sim_rng::SimRng;
use sim::surfaces::Surfaces;
use sim::vec2i::Vec2i;
use sim::vec3::Vec3;

const SEED: i64 = 1701;
const EPISODES: i32 = 24;
const TICKS: i32 = 90;
const SEATS: i32 = 8;
const APART: i32 = 300;
const MATCH_TICKS: i32 = 750;
const MATCH_EVERY: i32 = 150;
const LOOKS: [i32; 2] = [16384, 49152];

/// How near Godot's a point, a speed or a meter is held after one tick.
const FIRST_NEAR: f64 = 2e-6;

/// How near a seat or a prop still with Godot's is to it, after the later ticks.
const NEAR: f64 = 1e-4;

/// The ticks of a brawl Godot printed, and how many seats and props of all the brawls may be
/// off Godot's after each.
const TOLD: [(i32, i32); 5] = [(0, 0), (9, 7), (29, 9), (59, 13), (89, 22)];

/// How many of the brawls may tell another run of events than Godot's over their ninety ticks.
const EVENT_STRAYS: i32 = 2;

/// How many seats and props of the match may be off Godot's at its last checkpoint.
const MATCH_STRAYS: i32 = 3;

/// How many of the match's events, from its last, may come after the first that is not Godot's.
const MATCH_EVENTS_SHORT: usize = 8;

fn scenario() -> sim::sink_scenario::SinkScenario {
    sims::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [240.0, 3.25, 3.0, 12.0]], 0.0)
}

fn int(word: &str) -> i32 {
    word.parse().unwrap_or_else(|_| panic!("an int: {word}"))
}

fn numbers(words: &[String], from: usize, count: usize) -> Vec<f64> {
    (0..count)
        .map(|index| golden_text::number(&words[from + index]))
        .collect()
}

/// What Godot printed of a run: its events in order, and its other lines by kind and place.
#[derive(Default)]
struct Printed {
    events: Vec<String>,
    lines: IndexMap<String, Vec<String>>,
}

fn read(told: &mut Vec<String>) -> IndexMap<String, Printed> {
    let mut runs: IndexMap<String, Printed> = IndexMap::new();
    for line in golden_text::lines("match_sim") {
        let words: Vec<String> = golden_text::words(&line)
            .into_iter()
            .map(str::to_string)
            .collect();
        if words[0] == "told" {
            told.push(line[5..].to_string());
            continue;
        }

        let run = runs.entry(words[1].clone()).or_default();
        if words[0] == "event" {
            run.events.push(line);
        } else if words[0] == "spawn" || words[0] == "tick" {
            let key = format!("{} {}", words[0], words[2]);
            assert!(run.lines.insert(key, words).is_none());
        } else {
            let key = format!("{} {} {}", words[0], words[2], words[3]);
            assert!(run.lines.insert(key, words).is_none());
        }
    }

    runs
}

/// The tallies of one printed tick over every run that has it.
#[derive(Default)]
struct Tally {
    strays: i32,
    asked: i32,
    farthest: f64,
    strayed: Vec<String>,
}

#[test]
fn matches_play_as_godots() {
    crate::common::on_reference(|| {
        let mut told = Vec::new();
        let runs = read(&mut told);
        let mut rng = SimRng::new(SEED);
        let mut tallies: Vec<Tally> = (0..TOLD.len()).map(|_| Tally::default()).collect();
        let mut strayed_events = 0;
        let mut first_off = Vec::new();
        for episode in 0..EPISODES {
            let named = episode.to_string();
            let printed = &runs[&named];
            let rules = Arc::new(matches::reference_rules());
            let layout = Arc::new(common::deck::layout("steamer"));
            let config = Arc::new(MatchConfig::new(
                &matches::root(),
                (episode + 1) as i64,
                SEATS,
                Arc::clone(&rules),
                layout,
                Arc::new(scenario()),
                0,
            ));
            let mut sim = MatchSim::create(&config);
            let start = episode * APART;
            sim.state.tick = start;
            let mut looks = vec![0; SEATS as usize];
            for index in 0..sim.state.seats.len() {
                let seat = sim.state.seats[index].seat;
                let spawn = &printed.lines[&format!("spawn {seat}")];
                let point = numbers(spawn, 3, 3);
                let pos = Vec3::new(point[0], point[1], point[2]);
                let surface = sim
                    .surfaces
                    .borrow()
                    .under(pos, rules.step_height, Surfaces::NONE);
                let player = &mut sim.state.seats[index];
                player.pos = pos;
                player.surface = surface;
                assert_eq!(
                    player.surface,
                    int(&spawn[6]),
                    "the deck under seat {seat} of brawl {episode}"
                );
                player.last_look = LOOKS[(seat / 4) as usize];
                player.facing = InputFrame::yaw_angle(player.last_look);
                looks[seat as usize] = player.last_look;
            }

            let script = Script {
                named: &named,
                start,
                ticks: TICKS,
                looks: &looks,
                printed,
            };
            let events = play(&mut sim, &script, &mut rng, Some(&mut tallies), None);
            let same = same_until(&events, &printed.events);
            if same < events.len().max(printed.events.len()) {
                strayed_events += 1;
                first_off.push(format!(
                    "brawl {episode} after {same} of {} events",
                    printed.events.len()
                ));
            }

            // The first tick's events are Godot's, whatever comes later.
            assert_eq!(
                of(&events, 0),
                of(&printed.events, 0),
                "brawl {episode}: the first tick's events"
            );
        }

        for (index, &(tick, _)) in TOLD.iter().enumerate() {
            println!(
                "after tick {tick}: {} of {} off Godot's, the others within {:.3e}: {}",
                tallies[index].strays,
                tallies[index].asked,
                tallies[index].farthest,
                tallies[index].strayed.join("; ")
            );
        }

        println!(
            "{strayed_events} of {EPISODES} brawls tell another run of events: {}",
            first_off.join("; ")
        );
        for (index, &(tick, strays)) in TOLD.iter().enumerate() {
            assert!(tallies[index].asked >= EPISODES * SEATS, "tick {tick}");
            assert!(
                tallies[index].strays <= strays,
                "after tick {tick}: {}",
                tallies[index].strayed.join("; ")
            );
        }

        assert!(strayed_events <= EVENT_STRAYS, "{}", first_off.join("; "));
        the_match(&mut rng, &runs["match"], &told);
    });
}

/// The default match on SEED as MatchSim::create makes it, played MATCH_TICKS ticks, on the
/// reference's rules and bonus supply (ADR 0104 and 0106 changed the data's).
fn the_match(rng: &mut SimRng, printed: &Printed, told: &[String]) {
    let mut reference = (*matches::match_rules("default")).clone();
    reference.rules = Some(Arc::new(matches::reference_rules()));
    let mut config = MatchConfig::from_rules(&Arc::new(reference), SEED, SEATS, "", None);
    config.bonus_rules = Some(Arc::new(matches::reference_bonus_rules()));
    let config = Arc::new(config);
    let mut sim = MatchSim::create(&config);
    let mut transcript = MatchTranscript::new();
    transcript.hit(&sim.schedule);
    let text = transcript.text();
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    assert_eq!(lines, told, "her hit, as the transcript tells it");
    let mut looks = vec![0; SEATS as usize];
    for player in &sim.state.seats {
        let spawn = &printed.lines[&format!("spawn {}", player.seat)];
        let point = numbers(spawn, 3, 3);
        assert_eq!(
            player.pos,
            Vec3::new(point[0], point[1], point[2]),
            "seat {}'s spawn",
            player.seat
        );
        assert_eq!(
            player.surface,
            int(&spawn[6]),
            "the deck under seat {}",
            player.seat
        );
        assert_eq!(
            player.last_look,
            int(&spawn[7]),
            "where seat {} looks",
            player.seat
        );
        looks[player.seat as usize] = player.last_look;
    }

    let mut last = Tally::default();
    let script = Script {
        named: "match",
        start: 0,
        ticks: MATCH_TICKS,
        looks: &looks,
        printed,
    };
    let events = play(&mut sim, &script, rng, None, Some(&mut last));
    let same = same_until(&events, &printed.events);
    println!(
        "the match: {same} of {} events the same before one differs ({} told here); at its last checkpoint {} of {} off Godot's, the others within {:.3e}: {}",
        printed.events.len(),
        events.len(),
        last.strays,
        last.asked,
        last.farthest,
        last.strayed.join("; ")
    );

    // What the sinking announces is the timeline's, and its ticks the schedule's: the same.
    assert_eq!(
        sinking(&events),
        sinking(&printed.events),
        "the sinking's events"
    );
    assert!(
        same + MATCH_EVENTS_SHORT >= printed.events.len(),
        "the match's events"
    );
    assert!(last.asked >= SEATS);
    assert!(last.strays <= MATCH_STRAYS, "{}", last.strayed.join("; "));
}

/// What Godot's script played of a brawl: its name, so many ticks from a start, the seats'
/// looks it began with, and what it printed.
#[derive(Clone, Copy)]
struct Script<'a> {
    named: &'a str,
    start: i32,
    ticks: i32,
    looks: &'a [i32],
    printed: &'a Printed,
}

/// Steps a sim so many ticks from a start, its seats handed the frames the stream draws as
/// Godot's script draws them; its events as Godot's script prints them, its seats and props
/// held to Godot's after the ticks it printed.
fn play(
    sim: &mut MatchSim,
    script: &Script<'_>,
    rng: &mut SimRng,
    mut tallies: Option<&mut Vec<Tally>>,
    mut last: Option<&mut Tally>,
) -> Vec<String> {
    let Script {
        named,
        start,
        ticks,
        looks,
        printed,
    } = *script;
    let seats = sim.config.seats as usize;
    let mut moves = vec![Vec2i::new(0, 0); seats];
    let mut look = looks.to_vec();
    let mut shove_until = vec![0; seats];
    let mut brace = vec![0u8; seats];
    let mut events = Vec::new();
    for at in 0..ticks {
        let tick = start + at;
        let mut frames = Vec::with_capacity(seats);
        for seat in 0..seats {
            if at % 8 == 0 {
                if rng.randi_range(0, 7) == 0 {
                    moves[seat] = Vec2i::new(0, 0);
                } else {
                    let x = rng.randi_range(-127, 127);
                    let y = rng.randi_range(-127, 127);
                    moves[seat] = InputFrame::clamp_axes(Vec2i::new(x, y));
                }

                if rng.randi_range(0, 1) == 0 {
                    look[seat] =
                        SimMath::pos_mod(looks[seat] + rng.randi_range(-4096, 4096), 65536);
                } else {
                    look[seat] = rng.randi_range(0, 65535);
                }

                let held = rng.randi_range(1, 20);
                shove_until[seat] = if rng.randi_range(0, 1) == 0 {
                    at + held
                } else {
                    at
                };
                brace[seat] = u8::from(rng.randi_range(0, 9) == 0);
            }

            let mut buttons = 0;
            if at < shove_until[seat] {
                buttons |= InputFrame::SHOVE;
            }

            if brace[seat] == 1 {
                buttons |= InputFrame::BRACE;
            }

            if rng.randi_range(0, 39) == 0 {
                buttons |= InputFrame::JUMP;
            }

            if rng.randi_range(0, 29) == 0 {
                buttons |= InputFrame::GRAB;
            }

            frames.push(Some(InputFrame::new(
                seat as i32,
                tick,
                moves[seat],
                buttons,
                look[seat],
            )));
        }

        for sim_event in sim.step(&frames) {
            let name = if !sim_event.cell.is_empty() {
                sim_event.cell.clone()
            } else if !sim_event.platform.is_empty() {
                sim_event.platform.clone()
            } else {
                "-".to_string()
            };
            events.push(format!(
                "event {named} {at} {} {} {} {} {} {} {} {} {name}",
                sim_event.kind as i32,
                sim_event.seat,
                sim_event.target,
                sim_event.prop,
                sim_event.railing,
                sim_event.credit,
                sim_event.place,
                sim_event.cause as i32,
            ));
        }

        if let Some(tallies) = tallies.as_deref_mut() {
            for (index, &(told, _)) in TOLD.iter().enumerate() {
                if told == at {
                    let near = if at == 0 { FIRST_NEAR } else { NEAR };
                    hold(
                        named,
                        at,
                        &mut sim.state,
                        events.len() as i32,
                        printed,
                        near,
                        &mut tallies[index],
                    );
                }
            }
        } else if (at + 1) % MATCH_EVERY == 0 {
            let mut scratch = Tally::default();
            let tally = if at + 1 == ticks {
                last.as_deref_mut().expect("the last tally")
            } else {
                &mut scratch
            };
            hold(named, at, &mut sim.state, -1, printed, NEAR, tally);
        }
    }

    events
}

/// Every seat and prop of a state against Godot's after the same tick: one with Godot's adds
/// how far off it is to the farthest yet; another is counted, and named.
fn hold(
    named: &str,
    at: i32,
    state: &mut MatchState,
    events: i32,
    printed: &Printed,
    near: f64,
    tally: &mut Tally,
) {
    if at == 0 && events >= 0 {
        let told = &printed.lines[&format!("tick {at}")];
        assert_eq!(
            events,
            int(&told[3]),
            "brawl {named}: the first tick's events"
        );
        assert_eq!(
            state.broken_railings().len() as i32,
            int(&told[4]),
            "brawl {named}: broken railings"
        );
    }

    for player in &state.seats {
        let words = &printed.lines[&format!("seat {at} {}", player.seat)];
        let same = player.body as i32 == int(&words[10])
            && player.surface == int(&words[11])
            && player.stagger_ticks == int(&words[12])
            && player.action as i32 == int(&words[13])
            && player.hitstop == int(&words[14])
            && player.charge == int(&words[15])
            && player.shoves == int(&words[19]);
        let mut far = SimMath::max(
            farthest(player.pos, &numbers(words, 4, 3)),
            farthest(player.vel, &numbers(words, 7, 3)),
        );
        far = SimMath::max(
            far,
            (player.stamina - golden_text::number(&words[16])).abs(),
        );
        far = SimMath::max(far, (player.cold - golden_text::number(&words[17])).abs());
        far = SimMath::max(
            far,
            (player.fall_from - golden_text::number(&words[18])).abs(),
        );
        count(
            &format!("seat {named} {at} {}", player.seat),
            same,
            far,
            near,
            tally,
        );
    }

    for prop in &state.props {
        let words = &printed.lines[&format!("prop {at} {}", prop.prop)];
        let same = prop.body as i32 == int(&words[10])
            && prop.surface == int(&words[11])
            && prop.holder == int(&words[12]);
        let far = SimMath::max(
            farthest(prop.pos, &numbers(words, 4, 3)),
            farthest(prop.vel, &numbers(words, 7, 3)),
        );
        count(
            &format!("prop {named} {at} {}", prop.prop),
            same,
            far,
            near,
            tally,
        );
    }
}

fn count(what: &str, same: bool, far: f64, near: f64, tally: &mut Tally) {
    tally.asked += 1;
    if !same || far > near {
        tally.strays += 1;
        tally.strayed.push(format!(
            "{what}{}{far:.3e} off",
            if same { " " } else { " in another state, " }
        ));
        return;
    }

    tally.farthest = SimMath::max(tally.farthest, far);
}

fn farthest(actual: Vec3, expected: &[f64]) -> f64 {
    SimMath::max(
        SimMath::max(
            (actual.x - expected[0]).abs(),
            (actual.y - expected[1]).abs(),
        ),
        (actual.z - expected[2]).abs(),
    )
}

/// How many events two runs tell the same, in order, before one differs.
fn same_until(one: &[String], other: &[String]) -> usize {
    one.iter().zip(other).take_while(|(a, b)| a == b).count()
}

/// The events of one tick of a run.
fn of(events: &[String], at: i32) -> Vec<String> {
    events
        .iter()
        .filter(|line| int(golden_text::words(line)[2]) == at)
        .cloned()
        .collect()
}

/// The events of a run the sinking announces: those of no seat and no prop.
fn sinking(events: &[String]) -> Vec<String> {
    events
        .iter()
        .filter(|line| {
            let kind = int(golden_text::words(line)[3]);
            kind >= EventKind::Holed as i32
                && kind <= EventKind::HullParted as i32
                && kind != EventKind::KnockedDown as i32
        })
        .cloned()
        .collect()
}
