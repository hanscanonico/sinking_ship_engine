//! A match's state at a moment as one JSON document, for reading a replay on the CPU
//! (`replay_check --dump-at`): her pose, the seats left, and per seat its body, place and hands;
//! with a shadow bot beside each replayed seat, what a bot there thinks. Reads; changes nothing.

use sim::ai::bot_brain::Intent;
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::match_args::MatchArgs;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::prop_state::PropBody;
use sim::ship_pose::ShipPose;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use std::fmt::Write;
use std::sync::{Arc, Mutex};

/// A moment as a tick: `tick:N`, or a clock as the game's `--at` takes it (`MM:SS[.s]`,
/// `H:MM:SS` or seconds), rounded to the nearest tick as the game opens a replay there.
pub fn moment(text: &str) -> Result<i32, String> {
    if let Some(n) = text.strip_prefix("tick:") {
        return n
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|&t| t >= 0)
            .ok_or_else(|| format!("tick:N takes a whole number of ticks, not \"{n}\""));
    }
    let fine = text
        .split(':')
        .all(|part| part.trim().parse::<f64>().is_ok_and(|n| n >= 0.0));
    if !fine {
        return Err(format!(
            "a moment is MM:SS[.s], seconds or tick:N, not \"{text}\""
        ));
    }
    Ok((MatchArgs::clock_seconds(text) * Ticks::RATE as f64).round() as i32)
}

/// The ticks of `WHEN` or `A..B` (every `every` ticks from A, B included when it falls on one).
pub fn moments(text: &str, every: i32) -> Result<Vec<i32>, String> {
    let Some((from, to)) = text.split_once("..") else {
        return Ok(vec![moment(text)?]);
    };
    let (from, to) = (moment(from)?, moment(to)?);
    if to < from || every < 1 {
        return Err(format!(
            "{text}: a range runs forward, by a step of a tick or more"
        ));
    }
    Ok((from..=to).step_by(every as usize).collect())
}

/// What a seat's shadow bot thinks, as of the last tick asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Thought {
    pub does: Intent,
    pub target: i32,
    /// The first tick whose frame the bot would have sent differs from the one played, if any:
    /// none, and the seat was this bot all along, its thought the one that played.
    pub differs_from: Option<i32>,
}

/// A seat's thought where it has a shadow bot.
pub type Shadow = Option<Arc<Mutex<Thought>>>;

/// A seat played by its source (a replay's) with a bot beside it fed the same snapshots: what
/// the bot decides each tick is kept as its thought and set against the frame played, never sent.
pub struct Shadowed {
    played: Box<dyn InputSource>,
    bot: BotInputSource,
    last_played: Option<InputFrame>,
    thought: Arc<Mutex<Thought>>,
}

impl InputSource for Shadowed {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let frame = self.played.next_frame(tick);
        if frame.is_some() {
            self.last_played = frame;
        }
        let bot = self.bot.next_frame(tick).expect("a bot's frame");
        let mut thought = self.thought.lock().unwrap();
        thought.does = self.bot.brain.does;
        thought.target = self.bot.brain.target;
        let alike = self.last_played.is_some_and(|played| {
            (played.move_, played.look_yaw, played.buttons)
                == (bot.move_, bot.look_yaw, bot.buttons)
        });
        if !alike && thought.differs_from.is_none() {
            thought.differs_from = Some(tick);
        }
        frame
    }

    fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        self.played.observe(snapshot, pose);
        self.bot.observe(snapshot, pose);
    }

    fn weight(&self) -> u32 {
        self.bot.weight()
    }
}

/// The given seats' sources each with a shadow bot of the config's tier beside it (the bots
/// made as `bots::with_seats_on` makes them); per seat, its thought, none for the rest.
pub fn shadowed(
    config: &Arc<MatchConfig>,
    sources: Vec<Box<dyn InputSource>>,
    seats: &[i32],
) -> (Vec<Box<dyn InputSource>>, Vec<Shadow>) {
    let profile = Arc::new(
        BotProfile::for_tier(&config.data_root, &config.bot_tier)
            .expect("the bot profiles")
            .expect("the match's bot tier"),
    );
    if !seats.is_empty() {
        BotInputSource::decks_like(config);
    }
    let mut thoughts = Vec::new();
    let sources = sources
        .into_iter()
        .enumerate()
        .map(|(seat, played)| {
            let seat = seat as i32;
            if !seats.contains(&seat) {
                thoughts.push(None);
                return played;
            }
            let thought = Arc::new(Mutex::new(Thought {
                target: -1,
                ..Thought::default()
            }));
            thoughts.push(Some(Arc::clone(&thought)));
            let floors = BotInputSource::floors_of(config);
            let bot =
                BotInputSource::new(seat, Arc::clone(&profile), Arc::clone(config), Some(floors));
            Box::new(Shadowed {
                played,
                bot,
                last_played: None,
                thought,
            }) as Box<dyn InputSource>
        })
        .collect();
    (sources, thoughts)
}

/// A number at a fixed precision, the same text on every run; `null` where it is not finite.
fn num(value: f64, places: usize) -> String {
    if value.is_finite() {
        format!("{value:.places$}")
    } else {
        "null".to_owned()
    }
}

fn vec3(v: Vec3) -> String {
    format!("[{}, {}, {}]", num(v.x, 3), num(v.y, 3), num(v.z, 3))
}

/// A JSON string, quoted and escaped.
pub fn text(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn list<T>(items: impl IntoIterator<Item = T>, each: impl Fn(T) -> String) -> String {
    let items: Vec<String> = items.into_iter().map(each).collect();
    format!("[{}]", items.join(", "))
}

/// The match as it stands (its state's tick, stepped so far): the tick and clock, her pose and
/// the seats left, then each of `seats` (none: all) on a line of its own, with its thought if kept.
pub fn moment_json(sim: &MatchSim, seats: &[i32], thoughts: &[Shadow]) -> String {
    let state = &sim.state;
    let pose = sim.pose();
    let tick = state.tick;
    let in_ = state.seats.iter().filter(|p| !p.is_out()).count();
    let swimming = state
        .seats
        .iter()
        .filter(|p| p.body == sim::player_state::PlayerBody::Swimming)
        .count();
    let standing = state.up.iter().filter(|&&up| up >= 0).count();
    let gone = sim.schedule.gone_tick();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{{\"tick\": {tick}, \"time\": {}, \"seconds\": {}, \"phase\": \"{:?}\", \"in\": {in_}, \
         \"dry\": {}, \"swimming\": {swimming}, \"winner\": {},",
        text(&crate::checks::clock(tick)),
        num(tick as f64 / Ticks::RATE as f64, 3),
        state.phase,
        in_ - swimming,
        state.winner()
    );
    let _ = write!(
        out,
        " \"ship\": {{\"sink\": {}, \"trim_deg\": {}, \"heel_deg\": {}, \
         \"lurch\": {}, \"highest_water\": {}, \"pieces\": {standing}, \"collapsed\": {}, \
         \"broken_railings\": {}, \"gone_at\": {}}},\n \"seats\": [",
        num(pose.sink, 3),
        num(pose.trim_deg, 2),
        num(pose.heel_deg, 2),
        num(pose.lurch, 3),
        num(pose.highest_water(), 3),
        list(&pose.collapsed, |name| text(name)),
        pose.broken_railings.len(),
        if gone >= 0 {
            text(&crate::checks::clock(gone))
        } else {
            "null".to_owned()
        }
    );
    let kinds = sim.config.bonus_rules.as_ref().map(|rules| &rules.kinds);
    let shown: Vec<_> = state
        .seats
        .iter()
        .filter(|p| seats.is_empty() || seats.contains(&p.seat))
        .collect();
    for (n, p) in shown.iter().enumerate() {
        let water = pose.of_piece(p.piece).water_height(p.pos) - p.pos.y;
        let holding = state
            .props
            .iter()
            .filter(|prop| prop.holder == p.seat && prop.body == PropBody::Held)
            .map(|prop| {
                let kind = &sim.config.ship.props[prop.prop as usize].kind;
                format!("{{\"prop\": {}, \"kind\": {}}}", prop.prop, text(kind))
            })
            .next()
            .unwrap_or_else(|| "null".to_owned());
        let bonuses = list(&p.bonuses, |&kind| {
            kinds
                .and_then(|kinds| kinds.get(kind as usize))
                .map_or_else(|| kind.to_string(), |k| text(&k.title))
        });
        let bot = match thoughts.get(p.seat as usize).and_then(|t| t.as_ref()) {
            // A seat the bot did not play (a player's): its thought, on presses never played, is none.
            Some(thought) => match *thought.lock().unwrap() {
                Thought {
                    does,
                    target,
                    differs_from: None,
                } => format!(
                    "{{\"played_as_bot\": true, \"intent\": \"{does:?}\", \"target\": {target}}}"
                ),
                Thought {
                    differs_from: Some(at),
                    ..
                } => format!("{{\"played_as_bot\": false, \"differs_from\": {at}}}"),
            },
            None => "null".to_owned(),
        };
        let _ = write!(
            out,
            "\n  {{\"seat\": {}, \"body\": \"{:?}\", \"out\": {}, \"place\": {}, \"out_cause\": \"{:?}\", \
             \"piece\": {}, \"surface\": {}, \"room\": {}, \"pos\": {}, \"vel\": {}, \
             \"facing_deg\": {}, \"water_over_feet\": {}, \"climbing\": {}, \"action\": \"{:?}\", \
             \"bracing\": {}, \"stamina\": {}, \"exhausted\": {}, \"stagger_ticks\": {}, \
             \"cold\": {}, \"breath\": {}, \"holding\": {holding}, \"bonuses\": {bonuses}, \
             \"last_hit_by\": {}, \"shoves\": {}, \"bot\": {bot}}}{}",
            p.seat,
            p.body,
            p.is_out(),
            p.place,
            p.out_cause,
            p.piece,
            p.surface,
            text(&crate::checks::room(&sim.config, p)),
            vec3(p.pos),
            vec3(p.vel),
            num(p.facing.to_degrees(), 1),
            num(water, 3),
            p.is_climbing(),
            p.action,
            p.bracing,
            num(p.stamina, 3),
            p.exhausted,
            p.stagger_ticks,
            num(p.cold, 2),
            num(p.breath, 2),
            p.last_hit_by,
            p.shoves,
            if n + 1 < shown.len() { "," } else { "" }
        );
    }
    out.push_str("\n ]}");
    out
}
