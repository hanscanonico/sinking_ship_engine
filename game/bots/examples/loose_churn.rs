//! Bonuses knocked loose, bots only (ADR 0113): knocks a minute, who takes each (shover, victim,
//! third seat), how long it lay, how often two seats pass one back and forth. `-- [titanic,steamer,
//! tug] [1..3] [8] [settle=S loser=S knocker=S flight=M]`, the last changing the data's rules.

use sim::bonus_rules::BonusRules;
use sim::match_config::MatchConfig;
use sim::sim_event::{EventKind, SimEvent};
use sim::ticks::Ticks;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A bonus knocked loose and lying: its kind, the seat it came from, its shover, the tick.
struct Lying {
    kind: i32,
    victim: i32,
    shover: i32,
    tick: i32,
}

/// What became of loosed bonuses, summed.
#[derive(Default, Clone)]
struct Tally {
    knocks: usize,
    by_shover: usize,
    by_victim: usize,
    by_third: usize,
    gone: usize,
    left: usize,
    /// Knocks of a kind between the same two seats, either way, within PING_PONG of the last.
    ping_pong: usize,
    /// Knocks of a bonus straight back: from a seat that took a loosed one of the kind within
    /// PING_PONG, by the other seat of the shove that loosed it.
    back: usize,
    /// Seconds each taken one lay.
    waits: Vec<f64>,
    seconds: f64,
}

/// How soon a knock of the same kind between the same two seats counts as the same churn, in s.
const PING_PONG: f64 = 15.0;

impl Tally {
    fn add(&mut self, other: &Tally) {
        self.knocks += other.knocks;
        self.by_shover += other.by_shover;
        self.by_victim += other.by_victim;
        self.by_third += other.by_third;
        self.gone += other.gone;
        self.left += other.left;
        self.ping_pong += other.ping_pong;
        self.back += other.back;
        self.waits.extend(&other.waits);
        self.seconds += other.seconds;
    }

    fn line(&self, name: &str) -> String {
        let taken = (self.by_shover + self.by_victim + self.by_third).max(1) as f64;
        let share = |n: usize| 100.0 * n as f64 / taken;
        let mut waits = self.waits.clone();
        waits.sort_by(f64::total_cmp);
        let median = waits.get(waits.len() / 2).copied().unwrap_or(f64::NAN);
        let minutes = self.seconds / 60.0;
        format!(
            "| {name} | {:.1} | {} | {:.1} | {:.0}% | {:.0}% | {:.0}% | {} | {} | {:.2} | {:.0}% | {:.0}% |",
            minutes,
            self.knocks,
            self.knocks as f64 / minutes.max(1e-9),
            share(self.by_shover),
            share(self.by_victim),
            share(self.by_third),
            self.gone,
            self.left,
            median,
            100.0 * self.ping_pong as f64 / self.knocks.max(1) as f64,
            100.0 * self.back as f64 / self.knocks.max(1) as f64,
        )
    }
}

fn header() -> &'static str {
    "| match | min | knocks | /min | shover | victim | third | lost | left | median s | ping-pong | back |\n\
     |---|---|---|---|---|---|---|---|---|---|---|---|"
}

/// One bots-only match played to its end: its tally, and per kind.
fn play(
    ship: &str,
    seed: u64,
    seats: usize,
    knobs: &[(String, f64)],
) -> (Tally, BTreeMap<i32, Tally>) {
    let config = with_knobs(&bots::config(ship, seed, seats), knobs);
    let mut runner = bots::bots_only(&config, None);
    let mut lying: BTreeMap<i32, Lying> = BTreeMap::new();
    let mut tally = Tally::default();
    let mut kinds: BTreeMap<i32, Tally> = BTreeMap::new();
    let mut last_knock: BTreeMap<(i32, i32, i32), i32> = BTreeMap::new();
    // Per seat and kind, the last loosed one it took: when, and the two seats of its shove.
    let mut took: BTreeMap<(i32, i32), (i32, i32, i32)> = BTreeMap::new();
    while !runner.is_over() {
        let before: Vec<i32> = runner.sim.state.bonuses.iter().map(|b| b.id).collect();
        let events: Vec<SimEvent> = runner.step();
        let tick = runner.tick();
        let now: Vec<(i32, i32)> = runner
            .sim
            .state
            .bonuses
            .iter()
            .map(|b| (b.id, b.kind))
            .collect();
        // Knocked loose this tick: they land as the tick ends, first among what lands, in order.
        let mut knocked: Vec<&SimEvent> = events
            .iter()
            .filter(|e| e.kind == EventKind::BonusKnockedLoose)
            .collect();
        for event in &knocked {
            tally.knocks += 1;
            kinds.entry(event.bonus).or_default().knocks += 1;
            let pair = (
                event.bonus,
                event.seat.min(event.credit),
                event.seat.max(event.credit),
            );
            if let Some(&then) = last_knock.get(&pair) {
                if f64::from(tick - then) * Ticks::SECONDS_PER_TICK <= PING_PONG {
                    tally.ping_pong += 1;
                    kinds.entry(event.bonus).or_default().ping_pong += 1;
                }
            }
            last_knock.insert(pair, tick);
            if let Some(&(then, victim, shover)) = took.get(&(event.seat, event.bonus)) {
                let soon = f64::from(tick - then) * Ticks::SECONDS_PER_TICK <= PING_PONG;
                if soon && (event.credit == victim || event.credit == shover) {
                    tally.back += 1;
                    kinds.entry(event.bonus).or_default().back += 1;
                }
            }
        }
        for &(id, kind) in &now {
            if before.contains(&id) {
                continue;
            }
            if let Some(at) = knocked.iter().position(|e| e.bonus == kind) {
                let event = knocked.remove(at);
                lying.insert(
                    id,
                    Lying {
                        kind,
                        victim: event.seat,
                        shover: event.credit,
                        tick,
                    },
                );
            }
        }
        // Lost on landing: knocked, never lying.
        for event in knocked {
            tally.gone += 1;
            kinds.entry(event.bonus).or_default().gone += 1;
        }
        let vanished: Vec<i32> = lying
            .keys()
            .copied()
            .filter(|id| !now.iter().any(|(i, _)| i == id))
            .collect();
        let mut vanished = vanished;
        for event in events
            .iter()
            .filter(|e| e.kind == EventKind::BonusTaken && e.spot == -1)
        {
            let Some(at) = vanished.iter().position(|id| lying[id].kind == event.bonus) else {
                continue;
            };
            let id = vanished.remove(at);
            let was = lying.remove(&id).expect("lying");
            let wait = f64::from(tick - was.tick) * Ticks::SECONDS_PER_TICK;
            took.insert((event.seat, was.kind), (tick, was.victim, was.shover));
            for t in [&mut tally, kinds.entry(was.kind).or_default()] {
                if event.seat == was.shover {
                    t.by_shover += 1;
                } else if event.seat == was.victim {
                    t.by_victim += 1;
                } else {
                    t.by_third += 1;
                }
                t.waits.push(wait);
            }
        }
        for id in vanished {
            let was = lying.remove(&id).expect("lying");
            tally.gone += 1;
            kinds.entry(was.kind).or_default().gone += 1;
        }
    }
    for was in lying.values() {
        tally.left += 1;
        kinds.entry(was.kind).or_default().left += 1;
    }
    tally.seconds = f64::from(runner.tick()) * Ticks::SECONDS_PER_TICK;
    for t in kinds.values_mut() {
        t.seconds = tally.seconds;
    }
    (tally, kinds)
}

/// A config of the same match, its bonus rules changed by the knobs given.
fn with_knobs(config: &Arc<MatchConfig>, knobs: &[(String, f64)]) -> Arc<MatchConfig> {
    if knobs.is_empty() {
        return Arc::clone(config);
    }
    let mut rules = BonusRules::clone(config.bonus_rules.as_ref().expect("bonus rules"));
    for (name, value) in knobs {
        match name.as_str() {
            "settle" => rules.loose_settle = *value,
            "loser" => rules.loser_waits = *value,
            "knocker" => rules.knocker_waits = *value,
            "flight" => rules.knock_flight = *value,
            other => panic!("no knob {other}"),
        }
    }
    let mut made = MatchConfig::new(
        &config.data_root,
        config.match_seed,
        config.seats,
        Arc::clone(&config.rules),
        Arc::clone(&config.ship),
        Arc::clone(&config.scenario),
        config.countdown_ticks,
    );
    made.humans = config.humans;
    made.bot_tier = config.bot_tier.clone();
    made.bonus_rules = Some(Arc::new(rules));
    Arc::new(made)
}

fn main() {
    let (knobs, args): (Vec<String>, Vec<String>) =
        std::env::args().skip(1).partition(|arg| arg.contains('='));
    let knobs: Vec<(String, f64)> = knobs
        .iter()
        .map(|knob| {
            let (name, value) = knob.split_once('=').expect("name=value");
            (name.to_owned(), value.parse().expect("a number"))
        })
        .collect();
    let ships: Vec<String> = args
        .first()
        .map_or("titanic,steamer,tug", |s| s.as_str())
        .split(',')
        .map(str::to_owned)
        .collect();
    let seeds: Vec<u64> = match args.get(1).map(|s| s.as_str()) {
        Some(range) if range.contains("..") => {
            let (a, b) = range.split_once("..").expect("a range");
            (a.parse().expect("a seed")..=b.parse().expect("a seed")).collect()
        }
        Some(one) => vec![one.parse().expect("a seed")],
        None => (1..=3).collect(),
    };
    let seats: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(8);
    let names: Vec<String> = bots::config(&ships[0], seeds[0], seats)
        .bonus_rules
        .as_ref()
        .map(|rules| rules.kinds.iter().map(|k| k.title.clone()).collect())
        .unwrap_or_default();
    let mut all = Tally::default();
    let mut all_kinds: BTreeMap<i32, Tally> = BTreeMap::new();
    println!("{}", header());
    for ship in &ships {
        for &seed in &seeds {
            let (tally, kinds) = play(ship, seed, seats, &knobs);
            println!("{}", tally.line(&format!("{ship} {seed}")));
            all.add(&tally);
            for (kind, t) in kinds {
                all_kinds.entry(kind).or_default().add(&t);
            }
        }
    }
    println!("{}", all.line("all"));
    println!("\n{}", header().replace("| match |", "| kind |"));
    for (kind, t) in &all_kinds {
        let mut t = t.clone();
        t.seconds = all.seconds;
        let name = names.get(*kind as usize).cloned().unwrap_or_default();
        println!("{}", t.line(&name));
    }
}
