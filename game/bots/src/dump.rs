//! A match's moment as one JSON document, with shadow bots' thoughts (`replay_check --dump-at`).

use sim::ai::bot_brain::Intent;
use sim::ai::bot_input_source::BotInputSource;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::match_args::MatchArgs;
use sim::match_setup::MatchSetup;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerState;
use sim::prop_state::PropBody;
use sim::ship_pose::ShipPose;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use std::fmt::Write;
use std::sync::{Arc, Mutex};

/// `tick:N`, or a clock as the game's `--at` takes it, rounded to the nearest tick as it does.
pub fn moment(text: &str) -> Result<i32, String> {
    if let Some(n) = text.strip_prefix("tick:") {
        return n
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|&t| t >= 0)
            .ok_or_else(|| format!("tick:N takes a whole number of ticks, not \"{n}\""));
    }
    MatchArgs::read_clock(text)
        .map(|seconds| (seconds * Ticks::RATE as f64).round() as i32)
        .ok_or_else(|| format!("a moment is MM:SS[.s], seconds or tick:N, not \"{text}\""))
}

/// `WHEN` or `A..B`, every `every` ticks from A; B included when it falls on one.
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

/// As of the last tick asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Thought {
    pub does: Intent,
    pub target: i32,
    /// None: the seat was this bot all along.
    pub differs_from: Option<i32>,
}

pub type Shadow = Option<Arc<Mutex<Thought>>>;

/// A bot beside a replayed seat, fed its snapshots: its frames are kept, never sent.
struct Shadowed {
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

/// Every seat its replayed source, beside it a bot shadowing each seat in `seats`.
pub fn shadowed(
    sources: Vec<Box<dyn InputSource>>,
    seats: &[i32],
) -> (MatchSetup<'static>, Vec<Shadow>) {
    let thoughts: Vec<Shadow> = (0..sources.len() as i32)
        .map(|seat| {
            seats.contains(&seat).then(|| {
                Arc::new(Mutex::new(Thought {
                    target: -1,
                    ..Thought::default()
                }))
            })
        })
        .collect();
    let mut setup = MatchSetup::bots();
    let mut shadowed = Vec::new();
    for (seat, played) in (0..).zip(sources) {
        if seats.contains(&seat) {
            shadowed.push(Some(played));
        } else {
            shadowed.push(None);
            setup = setup.seat(seat, played);
        }
    }
    let kept = thoughts.clone();
    let setup = setup.wrap(move |seat, bot| {
        let at = seat as usize;
        Box::new(Shadowed {
            played: shadowed[at].take().expect("a replayed seat"),
            bot,
            last_played: None,
            thought: Arc::clone(kept[at].as_ref().expect("a shadow's thought")),
        })
    });
    (setup, thoughts)
}

/// Metres round a dumped seat within which her loose props are listed.
const PROPS_WITHIN: f64 = 10.0;

/// Fixed precision, the same text on every run; `null` where not finite.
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

/// `seats` empty: all, each on a line of its own.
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
    write_ship(&mut out, sim, &pose);
    out.push_str(",\n \"seats\": [");
    let shown: Vec<_> = state
        .seats
        .iter()
        .filter(|p| seats.is_empty() || seats.contains(&p.seat))
        .collect();
    for (n, p) in shown.iter().enumerate() {
        write_seat(&mut out, sim, &pose, p, thoughts);
        if n + 1 < shown.len() {
            out.push(',');
        }
    }
    out.push_str("\n ]");
    if !seats.is_empty() {
        let props = props_near(sim, &shown);
        let _ = write!(out, ",\n \"props_near\": {props}");
    }
    out.push('}');
    out
}

fn write_ship(out: &mut String, sim: &MatchSim, pose: &Arc<ShipPose>) {
    let state = &sim.state;
    let standing = state.up.iter().filter(|&&up| up >= 0).count();
    let gone = sim.schedule.gone_tick();
    let _ = write!(
        out,
        " \"ship\": {{\"sink\": {}, \"trim_deg\": {}, \"heel_deg\": {}, \
         \"lurch\": {}, \"highest_water\": {}, \"pieces\": {standing}, \"collapsed\": {}, \
         \"broken_railings\": {}, \"gone_at\": {}, \"standing\": {}, \"parts\": {}}}",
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
        },
        list(&pose.standing, |piece| piece.to_string()),
        list(1..=pose.pieces.len() as i32, |piece| {
            let part = pose.of_piece(piece);
            let at = part.transform.origin;
            format!(
                "{{\"piece\": {piece}, \"up\": {}, \"sink\": {}, \"trim_deg\": {}, \
                 \"heel_deg\": {}, \"origin\": [{}, {}, {}], \"gone_at\": {}}}",
                state.up.get(piece as usize).copied().unwrap_or(-1),
                num(part.sink, 3),
                num(part.trim_deg, 2),
                num(part.heel_deg, 2),
                num(at.x, 2),
                num(at.y, 2),
                num(at.z, 2),
                text(&crate::checks::clock(sim.schedule.piece_gone_tick(piece)))
            )
        })
    );
}

fn write_seat(
    out: &mut String,
    sim: &MatchSim,
    pose: &Arc<ShipPose>,
    p: &PlayerState,
    thoughts: &[Shadow],
) {
    let state = &sim.state;
    let kinds = sim.config.bonus_rules.as_ref().map(|rules| &rules.kinds);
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
             \"facing_deg\": {}, \"water_over_feet\": {}, \"over_the_sea\": {}, \"climbing\": {}, \"action\": \"{:?}\", \
             \"bracing\": {}, \"stamina\": {}, \"exhausted\": {}, \"stagger_ticks\": {}, \
             \"cold\": {}, \"breath\": {}, \"holding\": {holding}, \"bonuses\": {bonuses}, \
             \"last_hit_by\": {}, \"shoves\": {}, \"bot\": {bot}}}",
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
            num(pose.of_piece(p.piece).world_height(p.pos), 3),
            p.is_climbing(),
            p.action,
            p.bracing,
            num(p.stamina, 3),
            p.exhausted,
            p.stagger_ticks,
            num(p.cold, 2),
            num(p.breath, 2),
            p.last_hit_by,
            p.shoves
        );
}

fn props_near(sim: &MatchSim, shown: &[&PlayerState]) -> String {
    let near = |prop: &&sim::prop_state::PropState| {
        prop.body != PropBody::Lost
            && shown
                .iter()
                .any(|p| (prop.pos - p.pos).length() < PROPS_WITHIN)
    };
    list(sim.state.props.iter().filter(near), |prop| {
        format!(
            "\n  {{\"prop\": {}, \"kind\": {}, \"body\": \"{:?}\", \"pos\": {}, \"vel\": {}, \
                 \"surface\": {}, \"shoved_by\": {}, \"shoved_at\": {}}}",
            prop.prop,
            text(&sim.config.ship.props[prop.prop as usize].kind),
            prop.body,
            vec3(prop.pos),
            vec3(prop.vel),
            prop.surface,
            prop.shoved_by,
            prop.shoved_at
        )
    })
}
