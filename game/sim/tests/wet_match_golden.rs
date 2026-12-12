//! MatchSim in the water on the trawler held to the Godot game's (`tests/golden/wet_match.txt`,
//! by `tools/cs_goldens.py`): scripted brawls as she goes under, then a buoy, a bonus and a swim.
//! Starts to the bit; after a tick within 32-bit rounding; later, strays to the C#'s count.

use crate::common;

use sim::surfaces::ObstacleBody;
use std::sync::Arc;

use common::{golden_text, matches, sims};
use indexmap::IndexMap;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::match_state::MatchState;
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::sim_rng::SimRng;
use sim::surfaces::Surfaces;
use sim::vec2i::Vec2i;
use sim::vec3::Vec3;

const SEED: i64 = 2912;
const SEATS: i32 = 8;
const EPISODES: i32 = 12;
const TICKS: i32 = 120;
const FIRST: i32 = 2400;
const STEP: i32 = 400;
const RING: usize = 2;
const LOOKS: [i32; 2] = [16384, 49152];

/// How near Godot's a point, a speed or a meter is held after one tick.
const FIRST_NEAR: f64 = 2e-6;

/// How near a seat or a prop still with Godot's is to it, after the later ticks.
const NEAR: f64 = 1e-4;

/// The ticks of a brawl Godot printed, and how many seats and props of all the brawls may be
/// off Godot's after each.
const TOLD: [(i32, i32); 5] = [(0, 0), (9, 7), (29, 9), (59, 8), (119, 9)];

/// How many of the brawls may tell another run of events than Godot's over their ticks.
const EVENT_STRAYS: i32 = 1;

fn scenario() -> sim::sink_scenario::SinkScenario {
    sims::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [240.0, 2.2, 2.0, 8.0]], 0.0)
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

fn read() -> IndexMap<String, Printed> {
    let mut runs: IndexMap<String, Printed> = IndexMap::new();
    for line in golden_text::lines("wet_match") {
        let words: Vec<String> = golden_text::words(&line)
            .into_iter()
            .map(str::to_string)
            .collect();
        let run = runs.entry(words[1].clone()).or_default();
        let key = match words[0].as_str() {
            "event" => {
                run.events.push(line);
                continue;
            }
            "spot" => "spot".to_string(),
            "spawn" | "tick" => format!("{} {}", words[0], words[2]),
            _ => format!("{} {} {}", words[0], words[2], words[3]),
        };
        assert!(run.lines.insert(key, words).is_none(), "{line}");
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
fn wet_brawls_play_as_godots() {
    crate::common::on_reference(|| {
        let runs = read();
        let mut rng = SimRng::new(SEED);
        let mut tallies: Vec<Tally> = (0..TOLD.len()).map(|_| Tally::default()).collect();
        let told: Vec<i32> = TOLD.iter().map(|&(tick, _)| tick).collect();
        let mut strayed_events = 0;
        let mut events = 0;
        let mut first_off = Vec::new();
        for episode in 0..EPISODES {
            let named = episode.to_string();
            let printed = &runs[&named];
            let rules = Arc::new(matches::reference_rules());
            let layout = Arc::new(common::deck::layout("trawler"));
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
            let start = FIRST + (episode * STEP);
            sim.state.tick = start;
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
                player.cold = 1.0 + (0.5 * seat as f64);
            }

            let script = Script {
                named: &named,
                start,
                ticks: TICKS,
                told: &told,
                first: None,
                printed,
            };
            let played = play(&mut sim, &script, &mut rng, &mut tallies);
            events += printed.events.len();
            let same = same_until(&played, &printed.events);
            if same < played.len().max(printed.events.len()) {
                strayed_events += 1;
                first_off.push(format!(
                    "brawl {episode} after {same} of {} events",
                    printed.events.len()
                ));
            }

            // The first tick's events are Godot's, whatever comes later.
            assert_eq!(
                of(&played, 0),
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
            "{strayed_events} of {EPISODES} brawls tell another run of events ({events} events in all): {}",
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

        // The scenes draw their frames on from the brawls' stream, as Godot's script does.
        buoy(&mut rng, &runs["buoy"]);
        bonus(&mut rng, &runs["bonus"]);
        swim(&mut rng, &runs["swim"]);
    });
}

/// A seat by the ring hung on her forecastle's port rail pressing Grab, one beside it, and two
/// in the sea off that side.
fn buoy(rng: &mut SimRng, printed: &Printed) {
    let layout = common::deck::layout("trawler");
    let ring = layout.props[RING].pos;
    let mut sim = sims::sim(4, Some(sims::calm_until(600.0)), Some(layout));
    sims::place(&mut sim, 0, ring + Vec3::new(0.0, 0.0, 0.6), -90.0);
    sims::place(&mut sim, 1, ring + Vec3::new(-1.0, 0.0, 1.9), 180.0);
    sims::swim(&mut sim, 2, Vec3::new(9.5, 0.0, -6.0), 90.0);
    sims::swim(&mut sim, 3, Vec3::new(6.0, 0.0, -6.0), 90.0);
    sim.state.seats[3].cold = 2.0;
    spawned(&sim, "buoy", printed);
    let first = IndexMap::from([(0, InputFrame::GRAB)]);
    scene(
        &mut sim,
        &Script {
            named: "buoy",
            start: 0,
            ticks: 90,
            told: &[0, 9, 29, 59, 89],
            first: Some(&first),
            printed,
        },
        rng,
        2,
    );
    let kinds = kinds(&printed.events);
    assert!(
        kinds.contains(&(EventKind::PropGrabbed as i32))
            && kinds.contains(&(EventKind::SeatOut as i32)),
        "Godot's scene takes the ring and loses a swimmer to the cold"
    );
}

/// A seat pressing Grab by a Double life brought aboard at the first of her bonus spots a body
/// stands clear beside, and one in the sea with a second of cold left.
fn bonus(rng: &mut SimRng, printed: &Printed) {
    let layout = common::deck::layout("trawler");
    let spots = layout.bonus_spots.clone();
    let kinds_played = vec![matches::double_life(), matches::high_jump()];
    let bonus_rules = matches::bonus_rules_of(600.0, 45.0, 0.0, Some(kinds_played));
    let mut sim = sims::bonus_sim(Some(bonus_rules), 2, Some(layout), None);
    let rules = matches::reference_rules();
    let mut chosen = -1;
    let mut beside = Vec3::ZERO;
    for (spot, bonus_spot) in spots.iter().enumerate() {
        beside = (bonus_spot.point - Vec3::new(0.9, 0.0, 0.0)).held();
        let surfaces = sim.surfaces.borrow();
        if surfaces.under(beside, rules.step_height, Surfaces::NONE) == Surfaces::NONE {
            continue;
        }

        let held = surfaces.obstacle_contacts(
            &ObstacleBody {
                ship_point: beside,
                radius: rules.body_radius,
                body_height: rules.body_height,
                step: rules.step_height,
                except_prop: Surfaces::NONE,
                crawl_height: f64::INFINITY,
                crawl_reach: -1.0,
                there: false,
            },
            None,
        );
        if held.is_empty() {
            chosen = spot as i32;
            break;
        }
    }

    assert_eq!(
        chosen,
        int(&printed.lines["spot"][2]),
        "the bonus spot a body stands clear beside"
    );
    sims::bring_aboard(&mut sim, chosen, 0);
    sims::place(&mut sim, 0, beside, 0.0);
    sims::swim(&mut sim, 1, Vec3::new(0.0, 0.0, 8.0), -90.0);
    sim.state.seats[1].cold = 1.0;
    spawned(&sim, "bonus", printed);
    let first = IndexMap::from([(0, InputFrame::GRAB)]);
    scene(
        &mut sim,
        &Script {
            named: "bonus",
            start: 0,
            ticks: 60,
            told: &[0, 9, 29, 59],
            first: Some(&first),
            printed,
        },
        rng,
        2,
    );
    assert!(
        kinds(&printed.events).contains(&(EventKind::BonusTaken as i32)),
        "Godot's scene takes the bonus"
    );
}

/// Four seats in the sea round her, one to four seconds of cold left.
fn swim(rng: &mut SimRng, printed: &Printed) {
    let mut sim = sims::sim(
        4,
        Some(sims::calm_until(600.0)),
        Some(common::deck::layout("trawler")),
    );
    let places = [
        Vec3::new(0.0, 0.0, 7.0),
        Vec3::new(0.0, 0.0, -7.0),
        Vec3::new(16.0, 0.0, 0.0),
        Vec3::new(-17.5, 0.0, 0.0),
    ];
    for (seat, &place) in places.iter().enumerate() {
        sims::swim(&mut sim, seat as i32, place, 90.0 * seat as f64);
        sim.state.seats[seat].cold = 1.0 + seat as f64;
    }

    spawned(&sim, "swim", printed);
    scene(
        &mut sim,
        &Script {
            named: "swim",
            start: 0,
            ticks: 150,
            told: &[0, 9, 29, 59, 149],
            first: None,
            printed,
        },
        rng,
        2,
    );
}

/// Every seat of a scene starts where Godot's did, on the deck it did, looking as it did.
fn spawned(sim: &MatchSim, named: &str, printed: &Printed) {
    for player in &sim.state.seats {
        let spawn = &printed.lines[&format!("spawn {}", player.seat)];
        let point = numbers(spawn, 3, 3);
        let what = format!("{named}: seat {}", player.seat);
        assert_eq!(
            player.pos,
            Vec3::new(point[0], point[1], point[2]),
            "{what}'s place"
        );
        assert_eq!(player.surface, int(&spawn[6]), "{what}'s deck");
        assert_eq!(player.last_look, int(&spawn[7]), "{what}'s look");
        assert_eq!(player.body as i32, int(&spawn[8]), "{what}'s body");
    }
}

/// What Godot's script played of a scene: its name, so many ticks from a start, the ticks it
/// told the seats and props at, the first tick's buttons, and what it printed.
#[derive(Clone, Copy)]
struct Script<'a> {
    named: &'a str,
    start: i32,
    ticks: i32,
    told: &'a [i32],
    first: Option<&'a IndexMap<i32, i32>>,
    printed: &'a Printed,
}

/// Plays a scene from its start and holds it to Godot's: its events the same, every one, and no more than so
/// many of its seats and props off Godot's over the ticks told.
fn scene(sim: &mut MatchSim, script: &Script<'_>, rng: &mut SimRng, strays: i32) {
    let Script {
        named,
        told,
        printed,
        ..
    } = *script;
    let mut tallies: Vec<Tally> = told.iter().map(|_| Tally::default()).collect();
    let events = play(sim, script, rng, &mut tallies);
    let off: i32 = tallies.iter().map(|tally| tally.strays).sum();
    let asked: i32 = tallies.iter().map(|tally| tally.asked).sum();
    let farthest = tallies
        .iter()
        .map(|tally| tally.farthest)
        .fold(0.0, SimMath::max);
    let strayed: Vec<String> = tallies
        .iter()
        .flat_map(|tally| tally.strayed.iter().cloned())
        .collect();
    let (events, godots) = until_godots_verdict(&events, &printed.events);
    let same = same_until(&events, &godots);
    println!(
        "{named}: {same} of {} events the same before one differs ({} told here); {off} of {asked} seats and props off Godot's over its ticks, the others within {farthest:.3e}: {}",
        godots.len(),
        events.len(),
        strayed.join("; ")
    );
    assert_eq!(
        tallies[0].strays,
        0,
        "{named}: after one tick {}",
        tallies[0].strayed.join("; ")
    );
    assert_eq!(events, godots, "{named}: its events");
    assert!(off <= strays, "{named}: {}", strayed.join("; "));
}

/// A scene's events and Godot's, as far as Godot's went: Godot played the battle royale, which
/// ends a match once one seat is left, where every match here is played for survival (ADR 0056)
/// and plays on. Where Godot gave a verdict, the events up to its tick, the verdict none of them.
fn until_godots_verdict(ours: &[String], godots: &[String]) -> (Vec<String>, Vec<String>) {
    let tick = |line: &String| int(golden_text::words(line)[2]);
    let verdict = godots
        .iter()
        .find(|line| kinds(&[(*line).clone()])[0] == EventKind::MatchEnded as i32);
    match verdict {
        None => (ours.to_vec(), godots.to_vec()),
        Some(verdict) => {
            let at = tick(verdict);
            let before = |lines: &[String]| -> Vec<String> {
                lines
                    .iter()
                    .filter(|line| {
                        tick(line) <= at
                            && kinds(&[(*line).clone()])[0] != EventKind::MatchEnded as i32
                    })
                    .cloned()
                    .collect()
            };
            (before(ours), before(godots))
        }
    }
}

/// Steps a sim so many ticks, its seats handed the stream's frames as Godot's script draws them
/// (on the first tick, `first`'s seats those buttons and no stick, the draws taken all the same);
/// events as the script prints them, seats and props held to Godot's after the ticks `told`.
fn play(
    sim: &mut MatchSim,
    script: &Script<'_>,
    rng: &mut SimRng,
    tallies: &mut [Tally],
) -> Vec<String> {
    let Script {
        named,
        start,
        ticks,
        told,
        first,
        printed,
    } = *script;
    let seats = sim.config.seats as usize;
    let mut moves = vec![Vec2i::new(0, 0); seats];
    let mut looks = vec![0; seats];
    for player in &sim.state.seats {
        looks[player.seat as usize] = player.last_look;
    }

    let mut look = looks.clone();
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

            let pressed = first.and_then(|first| first.get(&(seat as i32)));
            frames.push(Some(match pressed {
                Some(&pressed) if at == 0 => {
                    InputFrame::new(seat as i32, tick, Vec2i::new(0, 0), pressed, looks[seat])
                }
                _ => InputFrame::new(seat as i32, tick, moves[seat], buttons, look[seat]),
            }));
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
                "event {named} {at} {} {} {} {} {} {} {} {} {} {} {name}",
                sim_event.kind as i32,
                sim_event.seat,
                sim_event.target,
                sim_event.prop,
                sim_event.railing,
                sim_event.credit,
                sim_event.place,
                sim_event.cause as i32,
                sim_event.bonus,
                sim_event.spot,
            ));
        }

        for (index, &when) in told.iter().enumerate() {
            if when == at {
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
    let told = &printed.lines[&format!("tick {at}")];
    if at == 0 {
        assert_eq!(events, int(&told[3]), "{named}: the first tick's events");
        assert_eq!(
            state.broken_railings().len() as i32,
            int(&told[4]),
            "{named}: broken railings"
        );
        assert_eq!(
            state.bonuses.len() as i32,
            int(&told[5]),
            "{named}: bonuses aboard"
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
            && player.shoves == int(&words[19])
            && player.bonuses.len() as i32 == int(&words[21])
            && player.out_cause as i32 == int(&words[22]);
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
        far = SimMath::max(far, (player.breath - golden_text::number(&words[20])).abs());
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

/// The kinds of the events of a run.
fn kinds(events: &[String]) -> Vec<i32> {
    events
        .iter()
        .map(|line| int(golden_text::words(line)[3]))
        .collect()
}
