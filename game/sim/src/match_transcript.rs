//! A match told as text: first its iceberg hit — when, which side, along where and the area it
//! opens — and how the must-sink rule came to it; then one line per exit, per sinking event —
//! the physics' flooding, filling and spilling cells and her going — per railing broken, per
//! prop afloat and per prop lost, per prop grabbed, let go of or knocked loose (#273), per seat
//! a falling funnel knocks down, and per bonus come aboard, taken, spent (#307) or lost to the
//! sea (#311), by its kind's title once the transcript knows the match's (Bonuses); one for the
//! end; and where her sinking stood then, in physics time, how its bake ends and the worst her
//! bending came to: hit 00:21.4 · starboard · x 5.2…9.0 m · 0.034 m² must 8 thrown · 2 bakes ·
//! rung 3 00:20.0 Double life aboard · spot 9 00:41.3 seat 2 takes Double life · spot 9 00:52.3
//! seat 4 out · cold · place 6 00:58.1 seat 2's Double life spent 01:00.0 Double life aboard ·
//! spot 3 01:02.1 hold_bilge flooding 01:20.4 Double life lost · spot 3 01:31.0 seat 1 out ·
//! cold · place 5 · credit crate 2 02:21.0 seat 3 out · with her · place 2 winner seat 2 at
//! 02:21.0 · digest 9f3c… sinking at the end of the match: physics 0:02:18 (on the paced clock,
//! Q20) · seen 25% · sea 1.21 m up her · trim +2.1° · list -0.4° · hold_bilge full · hold 0.3 m
//! not played: gone at 0:09:12 · trim +31.0° · list +3.2° · founders by the head · fast bending
//! peak 0.05 of strength, x +1.5 m, sagging A survival match (MatchRules.MatchGoal) says so
//! first — "goal survival" — and after its verdict how many seats were still in at the plunge:
//! 3 of 8 seats in at the plunge 04:12.0 What `make match` prints. Seats are sim seat ids.
//!
//! Ported from the C# `MatchTranscript.cs`.

use crate::match_config::MatchConfig;
use crate::match_rules::MatchGoal;
use crate::match_runner::MatchRunner;
use crate::match_sim::MatchSim;
use crate::sim_event::EventKind;
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
use crate::sim_text::SimText;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::outcome_classifier;
use crate::sinking::outcome_classifier::Outcome;
use crate::sinking::outcome_classifier::OutcomeClassifier;
use crate::sinking::sink_timeline::SinkTimeline;
use crate::sinking::sink_timeline::TimelineEnd;
use crate::ticks::Ticks;
use crate::vec3::Vec3;
use std::sync::Arc;

/// How the results word her end (Founders), by the label that tells it, the first found first.
static FOUNDERS_BY: [(Outcome, &str); 8] = [
    (Outcome::BrokeInThree, "breaks in three"),
    (Outcome::BrokeInTwo, "breaks in two"),
    (Outcome::ByTheHead, "down by the head"),
    (Outcome::ByTheStern, "down by the stern"),
    (Outcome::OntoHerSide, "over on her side"),
    (Outcome::AfloatUpsideDown, "afloat upside down"),
    (Outcome::Aground, "aground"),
    (Outcome::Afloat, "stays afloat"),
];

/// A match told as text (the module's docs). What `make match` prints. Seats are sim seat ids.
#[derive(Clone, Debug, Default)]
pub struct MatchTranscript {
    lines: Vec<String>,
    ended: Option<SimEvent>,
    survival: bool,
    /// The titles of the match's bonus kinds, by index (Bonuses): none until it is told them.
    titles: Vec<String>,
}

impl MatchTranscript {
    pub const DIGEST_LENGTH: i32 = 16;

    /// How an exit's cause is worded, by its number (PlayerState.Cause).
    pub const CAUSES: &'static [&str] = &["none", "cold", "with her", "drowned"];

    pub fn new() -> Self {
        MatchTranscript::default()
    }

    /// How the results word her end (Founders), by the label that tells it, the first found first.
    pub fn founders_by() -> &'static [(outcome_classifier::Outcome, &'static str)] {
        &FOUNDERS_BY
    }

    /// Match time as mm:ss.t, from the tick count — tenths rounded down.
    pub fn clock(tick: i32) -> String {
        let tenths = tick.wrapping_mul(10) / Ticks::RATE;
        format!(
            "{}:{}.{}",
            two(tenths / 600),
            two(tenths / 10 % 60),
            tenths % 10
        )
    }

    /// The hit a schedule strikes, as the first line — and the sea's waves, where it has them; none for a match without one.
    pub fn hit(&mut self, schedule: &Arc<SinkSchedule>) {
        let Some(hit) = schedule.hit() else {
            return;
        };

        let damage = schedule.damage().expect("a hit's damage");
        let choice = schedule.choice().expect("a hit's choice");
        let came = if choice.sure {
            "sure hit".to_string()
        } else if choice.rung > 0 {
            format!("rung {}", choice.rung)
        } else {
            "drawn".to_string()
        };
        self.lines.insert(
            0,
            format!(
                "must {} thrown · {} bakes · {came}",
                choice.thrown, choice.bakes
            ),
        );
        self.lines.insert(
            0,
            format!(
                "hit {} · {} · x {}…{} m · {} m²{}",
                Self::clock(schedule.hit_tick()),
                hit.side_name(),
                SimText::fixed(damage.from_x, 1),
                SimText::fixed(damage.to_x, 1),
                SimText::fixed(damage.area(), 3),
                Self::sea_state(&damage)
            ),
        );
    }

    /// The goal a config plays, as the first line, for a survival match; nothing for the battle royale, whose transcripts stay as they were.
    pub fn goal(&mut self, config: &Arc<MatchConfig>) {
        self.survival = config.goal == MatchGoal::Survival;
        if self.survival {
            self.lines.insert(0, "goal survival".to_string());
        }
    }

    /// The bonus kinds a config plays with (#307), so its bonuses' lines name each by its kind's title; without, by "bonus kind" and its index.
    pub fn bonuses(&mut self, config: &Arc<MatchConfig>) {
        self.titles.clear();
        let Some(bonus_rules) = &config.bonus_rules else {
            return;
        };

        for kind in &bonus_rules.kinds {
            self.titles.push(kind.title.clone());
        }
    }

    /// A bonus of a kind, by its index, in words: its kind's title (Bonuses).
    fn titled(&self, kind: i32) -> String {
        if kind >= 0 && (kind as usize) < self.titles.len() {
            self.titles[kind as usize].clone()
        } else {
            format!("bonus kind {kind}")
        }
    }

    /// " · sea 1.1 m" for a hit struck in waves 1.1 m high; nothing for a still sea.
    pub fn sea_state(damage: &Arc<HitDamage>) -> String {
        if damage.wave_height > 0.0 {
            format!(" · sea {} m", SimText::fixed(damage.wave_height, 1))
        } else {
            String::new()
        }
    }

    pub fn add(&mut self, events: &[SimEvent]) {
        for sim_event in events {
            let at = Self::clock(sim_event.tick);
            let seat = sim_event.seat;
            let cell = &sim_event.cell;
            let line = match sim_event.kind {
                EventKind::SeatOut => format!(
                    "{at} seat {seat} out · {} · place {}{}",
                    Self::CAUSES[sim_event.cause as usize],
                    sim_event.place,
                    Self::crate_credit(sim_event)
                ),
                EventKind::MatchEnded => {
                    self.ended = Some(sim_event.clone());
                    continue;
                }
                EventKind::ShipLurching => format!(
                    "{at} lurch coming · heel {}°",
                    SimText::fixed_signed(sim_event.heel_deg, 0, true)
                ),
                EventKind::ShipLurched => format!(
                    "{at} lurched · heel {}°",
                    SimText::fixed_signed(sim_event.heel_deg, 0, true)
                ),
                EventKind::PlatformCollapsing => {
                    format!("{at} {} collapsing", sim_event.platform)
                }
                EventKind::PlatformCollapsed => format!("{at} {} collapsed", sim_event.platform),
                EventKind::RailingBroke => format!("{at} railing {} broke", sim_event.railing),
                EventKind::PropAfloat => format!("{at} prop {} afloat", sim_event.prop),
                EventKind::PropLost => format!("{at} prop {} lost", sim_event.prop),
                EventKind::PropGrabbed => format!("{at} seat {seat} grabs prop {}", sim_event.prop),
                EventKind::PropLetGo => {
                    format!("{at} seat {seat} lets go of prop {}", sim_event.prop)
                }
                EventKind::KnockedLoose => format!(
                    "{at} seat {seat}'s prop {} knocked loose by seat {}",
                    sim_event.prop, sim_event.credit
                ),
                EventKind::BonusCame => format!(
                    "{at} {} aboard · spot {}",
                    self.titled(sim_event.bonus),
                    sim_event.spot
                ),
                EventKind::BonusTaken => format!(
                    "{at} seat {seat} takes {} · spot {}",
                    self.titled(sim_event.bonus),
                    sim_event.spot
                ),
                EventKind::DoubleLifeSpent => {
                    format!("{at} seat {seat}'s {} spent", self.titled(sim_event.bonus))
                }
                EventKind::BonusLost => format!(
                    "{at} {} lost · spot {}",
                    self.titled(sim_event.bonus),
                    sim_event.spot
                ),
                EventKind::PlungeBegan => format!("{at} the plunge{}", Self::of_piece(sim_event)),
                EventKind::CellFlooding => format!("{at} {cell} flooding"),
                EventKind::CellFull => format!("{at} {cell} full"),
                EventKind::WaterSpilling => format!("{at} water through {cell}"),
                EventKind::ShipGone => format!("{at} {} is gone", Self::gone_name(sim_event)),
                EventKind::BoatsUseless => format!("{at} {cell} boats useless"),
                EventKind::AirTrapped => format!("{at} air trapped in {cell}"),
                EventKind::AirVented => format!("{at} air let out of {cell}"),
                EventKind::OpeningLeaking => format!("{at} {cell} leaking"),
                EventKind::OpeningGaveWay => format!("{at} {cell} gave way"),
                EventKind::FunnelStraining => format!("{at} {cell} creaking"),
                EventKind::FunnelFalling => format!("{at} {cell} falling"),
                EventKind::PowerLost => format!("{at} {cell} stopped"),
                EventKind::PowerBack => format!("{at} {cell} running again"),
                EventKind::LightsOut => format!("{at} lights out"),
                EventKind::LampsDrowned => format!("{at} {cell} lamps drowned"),
                EventKind::HullStressed => format!("{at} hull creaking"),
                EventKind::KnockedDown => format!("{at} seat {seat} knocked down by the {cell}"),
                EventKind::Grounded => {
                    format!("{at} she touches the bottom{}", Self::of_piece(sim_event))
                }
                EventKind::HullHinging => format!("{at} her hull hinging at {cell}"),
                EventKind::HullParted => format!("{at} her hull parts at {cell}"),
                _ => continue,
            };
            self.lines.push(line);
        }
    }

    /// Whose a physics event of the whole ship is once she has broken (SH33): " of piece n", or nothing for the whole ship.
    fn of_piece(sim_event: &SimEvent) -> String {
        if sim_event.cell.is_empty() {
            String::new()
        } else {
            format!(" of {}", sim_event.cell)
        }
    }

    /// Who is gone, "she" or "piece n".
    fn gone_name(sim_event: &SimEvent) -> String {
        if sim_event.cell.is_empty() {
            "she".to_string()
        } else {
            sim_event.cell.clone()
        }
    }

    /// " · credit crate n" for an exit a crate is credited with — " shoved by seat s" when a seat's shove sent it — and nothing for any other.
    fn crate_credit(sim_event: &SimEvent) -> String {
        if sim_event.prop == -1 {
            return String::new();
        }

        let mut line = format!(" · credit crate {}", sim_event.prop);
        if sim_event.credit != -1 {
            line += &format!(" shoved by seat {}", sim_event.credit);
        }

        line
    }

    /// The closing line: the verdict, or where the match was stopped, and the digest.
    pub fn finish(&mut self, runner: &MatchRunner) {
        let hex = runner.digest.hex();
        let digest = if hex.len() > Self::DIGEST_LENGTH as usize {
            &hex[..Self::DIGEST_LENGTH as usize]
        } else {
            hex
        };
        match &self.ended {
            None => self.lines.push(format!(
                "unfinished at {} · digest {digest}",
                Self::clock(runner.tick())
            )),
            Some(ended) if ended.seat == -1 => {
                // Under survival everyone out is no draw: the last out places first.
                let verdict = if self.survival { "all out" } else { "draw" };
                self.lines.push(format!(
                    "{verdict} at {} · digest {digest}",
                    Self::clock(ended.tick)
                ));
            }
            Some(ended) => self.lines.push(format!(
                "winner seat {} at {} · digest {digest}",
                ended.seat,
                Self::clock(ended.tick)
            )),
        }

        if self.survival {
            self.lines.push(Self::at_the_plunge(&runner.sim));
        }

        self.sinking(&runner.sim);
    }

    /// How many of a sim's seats were still in at her plunge (PlungeTick): those out on or after it, or never; or that she never plunged in what the match played.
    pub fn at_the_plunge(sim: &MatchSim) -> String {
        let plunge = sim.schedule.plunge_tick();
        if plunge < 0 || plunge >= sim.state.tick {
            return "no plunge while the match played".to_string();
        }

        let mut still = 0;
        for player in &sim.state.seats {
            if !player.is_out() || player.out_tick >= plunge {
                still += 1;
            }
        }

        format!(
            "{still} of {} seats in at the plunge {}",
            sim.state.seats.len(),
            Self::clock(plunge)
        )
    }

    /// Physics time as h:mm:ss, from whole seconds.
    pub fn physics_clock(seconds: f64) -> String {
        let whole = seconds as i32;
        format!(
            "{}:{}:{}",
            whole / 3600,
            two(whole / 60 % 60),
            two(whole % 60)
        )
    }

    /// Where a sim's sinking stood when the match ended or stopped — how long the physics had run, and through her paced clock what share of the whole sinking the match saw (R33), how far the sea had risen up her and the water over each wet cell's lowest corner, level with the world, as the piece holding it has them — and how its bake ends, past what the match played, with the labels read off it (OutcomeClassifier).
    fn sinking(&mut self, sim: &MatchSim) {
        let Some(timeline) = sim.schedule.timeline() else {
            return;
        };

        let tick = match &self.ended {
            Some(ended) => ended.tick,
            None => sim.state.tick,
        };
        let since = sim
            .schedule
            .physics_at(SimMath::max_i32(tick, sim.schedule.hit_tick()));
        let pose = sim.schedule.pose_at(tick);
        let whole = if timeline.is_gone() {
            timeline.gone_at
        } else {
            timeline.length()
        };
        let clocked = if sim.config.scenario.clock == 1.0 {
            "on the paced clock, Q20".to_string()
        } else {
            format!(
                "on the paced clock × {}, Q20",
                SimText::num(sim.config.scenario.clock)
            )
        };
        let mut line = format!(
            "sinking at the end of the match: physics {} ({clocked}) · seen {}% · sea {} m up her · trim {}° · list {}°",
            Self::physics_clock(since),
            SimText::fixed(SimMath::min(since / whole, 1.0) * 100.0, 0),
            SimText::fixed(pose.sink, 2),
            SimText::fixed_signed(pose.trim_deg, 1, true),
            SimText::fixed_signed(pose.heel_deg, 1, true)
        );
        let structure = sim.config.ship.structure.clone().expect("her structure");
        for named in &structure.cells {
            let leaf = Self::leaf_of(&sim.schedule, &named.name);
            let own = pose.of_piece(leaf);
            let of_leaf = sim.schedule.structure_of(leaf);
            let index = of_leaf.cell_named(&named.name);
            let cell = &of_leaf.cells[index as usize];
            let mut lowest = f64::INFINITY;
            let mut highest = f64::NEG_INFINITY;
            for corner in 0..8 {
                let point = Vec3::new(
                    if corner & 1 != 0 {
                        cell.high.x
                    } else {
                        cell.low.x
                    },
                    if corner & 2 != 0 {
                        cell.high.y
                    } else {
                        cell.low.y
                    },
                    if corner & 4 != 0 {
                        cell.high.z
                    } else {
                        cell.low.z
                    },
                );
                lowest = SimMath::min(lowest, own.world_height(point));
                highest = SimMath::max(highest, own.world_height(point));
            }

            let level = own.levels[index as usize];
            if level >= highest {
                line += &format!(" · {} full", cell.name);
            } else if level - lowest >= SinkTimeline::FIRST_WATER {
                line += &format!(" · {} {} m", cell.name, SimText::fixed(level - lowest, 2));
            }
        }

        self.lines.push(line);
        let ends = match timeline.end {
            TimelineEnd::Gone => format!("gone at {}", Self::physics_clock(timeline.gone_at)),
            TimelineEnd::Afloat => {
                format!("afloat from {}", Self::physics_clock(timeline.length()))
            }
            TimelineEnd::Capped => format!(
                "afloat at the cap, {}",
                Self::physics_clock(timeline.length())
            ),
            _ => format!("aground from {}", Self::physics_clock(timeline.length())),
        };

        // How she stood as she went — or as the bake ended — read off her pose then.
        let last = if timeline.is_gone() {
            sim.schedule.gone_tick()
        } else {
            sim.schedule.end_tick()
        };
        let going = sim.schedule.pose_at(last);
        let played = if since < whole {
            "not played"
        } else {
            "played to the end"
        };
        let labels = OutcomeClassifier::told(&OutcomeClassifier::labels(&timeline));
        self.lines.push(format!(
            "{played}: {ends} · trim {}° · list {}° · {labels}",
            SimText::fixed_signed(going.trim_deg, 1, true),
            SimText::fixed_signed(going.heel_deg, 1, true)
        ));
        self.lines.push(Self::bending(&timeline));
    }

    /// The share of a schedule's whole sinking — from the hit to her going, or to its bake's end when she does not go — the match had played by a tick, 0…1, in match time: what a player sat through of it. Not the transcript's "seen", the physics' share, which her paced clock (Q20) runs far ahead, drawing her end out. Read off the baked schedule alone (D7); 0 for a match without a sinking.
    pub fn share_played(schedule: &Arc<SinkSchedule>, tick: i32) -> f64 {
        let Some(timeline) = schedule.timeline() else {
            return 0.0;
        };

        let hit = schedule.hit_tick();
        let whole = if timeline.is_gone() {
            schedule.gone_tick()
        } else {
            schedule.end_tick()
        };
        SimMath::clamp(
            (tick - hit) as f64 / SimMath::max_i32(whole - hit, 1) as f64,
            0.0,
            1.0,
        )
    }

    /// How the results tell her fate in a line: the ship's name, how her sinking ends (Founders) and the share of it played by a tick, the match's end (SharePlayed) — "Steamer · down by the head · 27% of her sinking played". Empty for a match without a sinking. All of it is baked in the schedule (D7): nothing on a clock.
    pub fn fate_line(ship_name: &str, schedule: &Arc<SinkSchedule>, tick: i32) -> String {
        let Some(timeline) = schedule.timeline() else {
            return String::new();
        };

        Self::fate_told(
            ship_name,
            &OutcomeClassifier::labels(&timeline),
            Self::share_played(schedule, tick),
        )
    }

    /// The fate line of a ship whose sinking earns some labels, with a share of it played (FateLine).
    pub fn fate_told(
        ship_name: &str,
        labels_of: &[outcome_classifier::Outcome],
        share: f64,
    ) -> String {
        format!(
            "{ship_name} · {} · {}% of her sinking played",
            Self::founders(labels_of),
            SimText::fixed(SimMath::clamp(share, 0.0, 1.0) * 100.0, 0)
        )
    }

    /// How a sinking that earns some labels ends, in a few words: her hull parting first, the most of what befalls her, then the way she goes, or that she does not.
    pub fn founders(labels_of: &[outcome_classifier::Outcome]) -> String {
        for (label, worded) in FOUNDERS_BY.iter() {
            if labels_of.contains(label) {
                return worded.to_string();
            }
        }

        "her end untold".to_string()
    }

    /// The first piece of a schedule's sinking she ends in, aft to fore, that holds a cell of hers — the whole ship, while she does not break: the piece whose pose has the cell's water and where it stands.
    fn leaf_of(schedule: &Arc<SinkSchedule>, cell: &str) -> i32 {
        if schedule.piece_count() == 1 {
            return 0;
        }

        let timeline = schedule.timeline().expect("a broken ship's timeline");
        for leaf in timeline.pieces_at(f64::INFINITY) {
            if schedule.structure_of(leaf).cell_named(cell) != -1 {
                return leaf;
            }
        }

        0
    }

    /// How far a timeline's bending came toward her strength at its worst, where along her, and which way it bent her (HullGirder).
    pub fn bending(timeline: &Arc<SinkTimeline>) -> String {
        format!(
            "bending peak {} of strength, x {} m, {}",
            SimText::fixed(SimMath::abs(timeline.bending), 2),
            SimText::fixed_signed(timeline.bending_x, 1, true),
            if timeline.bending >= 0.0 {
                "hogging"
            } else {
                "sagging"
            }
        )
    }

    pub fn text(&self) -> String {
        self.lines.join("\n") + "\n"
    }
}

/// A number written with at least two digits (.NET's "00" format).
fn two(value: i32) -> String {
    if value < 0 {
        format!("-{:02}", value.unsigned_abs())
    } else {
        format!("{value:02}")
    }
}
