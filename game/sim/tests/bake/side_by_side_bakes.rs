//! SideBySideBakesTests (the sim's own, of no Godot test): the must-sink rule's bakes run side
//! by side (SideBySideBakes) choose what they choose run one after another
//! (MatchConfig.bake_some), to the bit — the same hit, damage and counts, and every state its
//! timeline keeps — at every width: over a Titanic whose rule bakes five hits (three drawn, a
//! rung and the sure hit), a small_titanic's three, a steamer whose quick check throws two out,
//! and ships her first hit sinks. Stopped part way, the rule finishes one bake after another on
//! the very same choice.
//!
//! C#'s SideBySideBakes lives beside the sim, not in it (the Socket package: threads); nothing
//! of the Rust port runs it yet, so its port is here, on scoped threads: each bake the rule
//! makes (Choosing.next) run a slice at a time on a worker of its own, so many at once, and
//! handed back (Choosing.baked) as each ends.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use crate::common::sinking as data;
use sim::shared::Shared;
use sim::sinking::must_sink::{Bake, Choice, Choosing};
use sim::{MatchChoices, MatchConfig};

/// How many bakes run at once by default (C#'s SideBySideBakes.Width).
const WIDTH: usize = 3;

/// How many steps a worker takes between looks at whether its bake is still wanted.
const SLICE: i64 = 8;

/// How long the caller waits on its workers between looks at whether it is to stop.
const LOOK: Duration = Duration::from_millis(20);

/// SideBySideBakes.Bake: bakes a config's sinking — every hit the rule makes baked side by side,
/// so many at once, till the rule has chosen or stop says to; whether it has — at once for a
/// match with nothing to bake. Stepped hears how many steps a worker took, from that worker's
/// thread.
fn bake_side_by_side(
    config: &MatchConfig,
    width: usize,
    stop: Option<&(dyn Fn() -> bool + Sync)>,
    stepped: Option<&(dyn Fn(i64) + Sync)>,
) -> bool {
    match config.choosing() {
        None => true,
        Some(choosing) => bake_choosing(&choosing, width, stop, stepped),
    }
}

/// Bakes the rule's hits side by side, so many at once, till it has chosen or stop says to;
/// whether it has. A bake past the one chosen is left unfinished; one left by a stop is never
/// handed back.
fn bake_choosing(
    choosing: &Shared<Choosing>,
    width: usize,
    stop: Option<&(dyn Fn() -> bool + Sync)>,
    stepped: Option<&(dyn Fn(i64) + Sync)>,
) -> bool {
    #[allow(clippy::disallowed_methods)] // the test is a host's: it runs bakes side by side
    std::thread::scope(|scope| {
        let (ended, back) = mpsc::channel::<(usize, Bake)>();
        // Each running bake's key and whether it is still wanted.
        let mut running: Vec<(usize, Arc<AtomicBool>)> = Vec::new();
        let mut keys = 0;
        loop {
            if choosing.borrow().is_done() || stop.is_some_and(|stop| stop()) {
                break;
            }

            while running.len() < width.max(1) {
                let next = choosing.borrow_mut().next();
                let Some(mut bake) = next else {
                    break;
                };

                let key = keys;
                keys += 1;
                let wanted = Arc::new(AtomicBool::new(true));
                running.push((key, Arc::clone(&wanted)));
                let ended = ended.clone();
                scope.spawn(move || {
                    while wanted.load(Ordering::Acquire) {
                        let before = bake.steps();
                        let over = bake.run(SLICE);
                        if let Some(stepped) = stepped {
                            stepped(i64::from(bake.steps() - before));
                        }

                        if over {
                            let _ = ended.send((key, bake));
                            return;
                        }
                    }
                });
            }

            if running.is_empty() {
                break;
            }

            let got = if stop.is_some() {
                back.recv_timeout(LOOK).ok()
            } else {
                back.recv().ok()
            };
            let mut handed = Vec::new();
            handed.extend(got);
            handed.extend(back.try_iter());
            for (key, bake) in handed {
                running.retain(|(running_key, _)| *running_key != key);
                choosing.borrow_mut().baked(bake);
            }
        }

        // Bakes no longer wanted — past the one chosen, or all of them on a stop — end at their
        // next slice, and the scope sees none left running once this returns.
        for (_, wanted) in &running {
            wanted.store(false, Ordering::Release);
        }

        choosing.borrow().is_done()
    })
}

fn config(ship: &str, seed: &str) -> Arc<MatchConfig> {
    let mut chosen = MatchChoices::new();
    chosen.ship = ship.to_string();
    chosen.seed_text = seed.to_string();
    chosen
        .config(&Arc::new(data::match_rules("default")), None)
        .expect("a match")
}

fn bits(text: &mut String, name: &str, value: f64) {
    text.push_str(&format!("{name} {}\n", value.to_bits() as i64));
}

/// Everything a choice holds, to the bit: its counts, its hit, its damage and its timeline's
/// every byte.
fn told(choice: &Choice) -> String {
    let mut text = format!(
        "draws {} thrown {} bakes {} rung {} sure {} received {}\n",
        choice.draws,
        choice.thrown,
        choice.bakes,
        choice.rung,
        if choice.sure { "True" } else { "False" },
        if choice.received { "True" } else { "False" }
    );
    let hit = choice.hit.as_ref().expect("its hit");
    bits(&mut text, "start", hit.start_x);
    bits(&mut text, "length", hit.length);
    bits(&mut text, "width", hit.width);
    bits(&mut text, "depth start", hit.depth_start);
    bits(&mut text, "depth end", hit.depth_end);
    bits(&mut text, "moment", hit.moment);
    bits(&mut text, "bite", hit.bite);
    text.push_str(&format!("side {}\n", hit.side));
    text.push_str(&format!("hit jammed {}\n", hit.jammed.join(",")));
    text.push_str(&format!("hit left open {}\n", hit.left_open.join(",")));
    let damage = choice.damage.as_ref().expect("its damage");
    bits(&mut text, "from", damage.from_x);
    bits(&mut text, "to", damage.to_x);
    bits(&mut text, "waves", damage.wave_height);
    bits(&mut text, "sea depth", damage.sea_depth);
    for opening in &damage.openings {
        text.push_str(&format!(
            "opening {} {}\n",
            opening.name,
            opening.area.to_bits() as i64
        ));
    }

    text.push_str(&format!("jammed {}\n", damage.jammed.join(",")));
    text.push_str(&format!("left open {}\n", damage.left_open.join(",")));
    text.push_str(&format!("weakened {}\n", damage.weakened.join(",")));
    let timeline = choice.timeline.as_ref().expect("its timeline");
    let origin: Vec<String> = timeline.origin.iter().map(i64::to_string).collect();
    text.push_str(&format!("origin {}\n", origin.join(",")));
    text.push_str(&format!("timeline {}\n", timeline.digest()));
    text
}

fn side_by_side_chooses_what_one_after_another_does(ship: &str, seed: &str, bakes: i32) {
    let alone = config(ship, seed).sinking().expect("a sinking");
    assert_eq!(
        alone.bakes, bakes,
        "the rule bakes as many hits one after another"
    );
    let told_alone = told(&alone);
    let bytes = alone.timeline.as_ref().expect("its timeline").to_bytes();
    for width in [1, 2, WIDTH, 5] {
        let config = config(ship, seed);
        assert!(
            bake_side_by_side(&config, width, None, None),
            "chosen, {width} at once"
        );
        let beside = config.sinking().expect("a sinking");
        assert_eq!(
            told(&beside),
            told_alone,
            "the same choice, {width} at once"
        );
        assert!(
            beside.timeline.as_ref().expect("its timeline").to_bytes() == bytes,
            "every state kept, byte for byte, {width} at once"
        );
    }
}

#[test]
fn side_by_side_chooses_what_one_after_another_does_titanic_1701() {
    side_by_side_chooses_what_one_after_another_does("titanic", "1701", 5);
}

#[test]
fn side_by_side_chooses_what_one_after_another_does_small_titanic_1701() {
    side_by_side_chooses_what_one_after_another_does("small_titanic", "1701", 3);
}

#[test]
fn side_by_side_chooses_what_one_after_another_does_steamer_1701() {
    side_by_side_chooses_what_one_after_another_does("steamer", "1701", 1);
}

#[test]
fn side_by_side_chooses_what_one_after_another_does_freighter_7() {
    side_by_side_chooses_what_one_after_another_does("freighter", "7", 1);
}

#[test]
fn side_by_side_chooses_what_one_after_another_does_titanic_2() {
    side_by_side_chooses_what_one_after_another_does("titanic", "2", 1);
}

#[test]
fn stopped_part_way_it_finishes_on_the_same_choice() {
    let alone = config("small_titanic", "1701")
        .sinking()
        .expect("a sinking");
    let config = config("small_titanic", "1701");
    let steps = AtomicI64::new(0);
    let made = bake_side_by_side(
        &config,
        3,
        Some(&|| steps.load(Ordering::Acquire) > 300),
        Some(&|taken| {
            steps.fetch_add(taken, Ordering::AcqRel);
        }),
    );
    assert!(!made, "stopped before the rule has chosen");
    assert!(steps.load(Ordering::Acquire) > 300, "its bakes part way on");
    let finished = config.sinking().expect("a sinking");
    assert_eq!(
        told(&finished),
        told(&alone),
        "its bakes run on one after another from where they stood"
    );
    assert!(
        finished.timeline.as_ref().expect("its timeline").to_bytes()
            == alone.timeline.as_ref().expect("its timeline").to_bytes(),
        "byte for byte"
    );
}

#[test]
fn a_match_with_nothing_to_bake_is_baked_at_once() {
    let calm = data::config(2, None, 1, None);
    assert!(bake_side_by_side(&calm, WIDTH, None, None), "a calm sea");
    assert!(calm.choosing().is_none(), "no rule to run");
}
