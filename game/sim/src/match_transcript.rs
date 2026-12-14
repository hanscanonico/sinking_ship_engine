//! A match told as text, one line per event worth reading: what `make match` prints.

use crate::match_config::MatchConfig;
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

/// Her end in words by label (Founders): the first one found wins.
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

#[derive(Clone, Debug, Default)]
pub struct MatchTranscript {
    lines: Vec<String>,
    ended: Option<SimEvent>,
    /// By bonus kind index; empty until `bonuses` tells them.
    titles: Vec<String>,
}

impl MatchTranscript {
    pub const DIGEST_LENGTH: i32 = 16;

    /// By PlayerState.Cause.
    pub const CAUSES: &'static [&str] = &["none", "cold", "with her", "drowned"];

    pub fn new() -> Self {
        MatchTranscript::default()
    }

    pub fn founders_by() -> &'static [(outcome_classifier::Outcome, &'static str)] {
        &FOUNDERS_BY
    }

    /// mm:ss.t, tenths rounded down.
    pub fn clock(tick: i32) -> String {
        let tenths = tick.wrapping_mul(10) / Ticks::RATE;
        format!(
            "{}:{}.{}",
            two(tenths / 600),
            two(tenths / 10 % 60),
            tenths % 10
        )
    }

    /// The hit as the first line, with the sea's waves; nothing without a hit.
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

    /// Without these, bonuses are named "bonus kind n".
    pub fn bonuses(&mut self, config: &Arc<MatchConfig>) {
        self.titles.clear();
        let Some(bonus_rules) = &config.bonus_rules else {
            return;
        };

        for kind in &bonus_rules.kinds {
            self.titles.push(kind.title.clone());
        }
    }

    fn titled(&self, kind: i32) -> String {
        if kind >= 0 && (kind as usize) < self.titles.len() {
            self.titles[kind as usize].clone()
        } else {
            format!("bonus kind {kind}")
        }
    }

    /// " · sea 1.1 m" for waves 1.1 m high; empty for a still sea.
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
                    "{at} {} aboard · {}",
                    self.titled(sim_event.bonus),
                    Self::lies(sim_event)
                ),
                EventKind::BonusTaken => format!(
                    "{at} seat {seat} takes {} · {}",
                    self.titled(sim_event.bonus),
                    Self::lies(sim_event)
                ),
                EventKind::BonusKnockedLoose => format!(
                    "{at} seat {seat}'s {} knocked loose by seat {}",
                    self.titled(sim_event.bonus),
                    sim_event.credit
                ),
                EventKind::BonusDropped => {
                    format!("{at} seat {seat} drops {}", self.titled(sim_event.bonus))
                }
                EventKind::DoubleLifeSpent => {
                    format!("{at} seat {seat}'s {} spent", self.titled(sim_event.bonus))
                }
                EventKind::Tackled => {
                    format!("{at} seat {seat} tackled by seat {}", sim_event.target)
                }
                EventKind::Kicked => format!("{at} seat {seat} kicks seat {}", sim_event.target),
                EventKind::PulledIn => {
                    format!("{at} seat {seat} pulled in by seat {}", sim_event.target)
                }
                EventKind::BonusLost => format!(
                    "{at} {} lost · {}",
                    self.titled(sim_event.bonus),
                    Self::lies(sim_event)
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

    fn lies(sim_event: &SimEvent) -> String {
        if sim_event.spot >= 0 {
            format!("spot {}", sim_event.spot)
        } else {
            "loose".to_string()
        }
    }

    /// " of piece n" once she has broken; empty for the whole ship.
    fn of_piece(sim_event: &SimEvent) -> String {
        if sim_event.cell.is_empty() {
            String::new()
        } else {
            format!(" of {}", sim_event.cell)
        }
    }

    fn gone_name(sim_event: &SimEvent) -> String {
        if sim_event.cell.is_empty() {
            "she".to_string()
        } else {
            sim_event.cell.clone()
        }
    }

    /// " · credit crate n", plus " shoved by seat s" when a seat's shove sent it.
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
                // Everyone out is no draw: the last out places first.
                self.lines.push(format!(
                    "all out at {} · digest {digest}",
                    Self::clock(ended.tick)
                ));
            }
            Some(ended) => {
                // Play goes on after a win (ADR 0107): how far, where it did.
                let last = runner.tick() - 1;
                let on = if last > ended.tick {
                    format!(" · played on to {}", Self::clock(last))
                } else {
                    String::new()
                };
                self.lines.push(format!(
                    "winner seat {} at {}{on} · digest {digest}",
                    ended.seat,
                    Self::clock(ended.tick)
                ));
            }
        }

        self.lines.push(Self::at_the_plunge(&runner.sim));

        self.sinking(&runner.sim);
    }

    /// Seats still in at her plunge (PlungeTick): out on or after it, or never.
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

    /// h:mm:ss from seconds.
    pub fn physics_clock(seconds: f64) -> String {
        let whole = seconds as i32;
        format!(
            "{}:{}:{}",
            whole / 3600,
            two(whole / 60 % 60),
            two(whole % 60)
        )
    }

    /// Where her sinking stood when the match ended or stopped.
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

    /// 0..1 in match time, what a player sat through; not "seen", which her paced clock outruns.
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

    /// "Steamer · down by the head · 27% of her sinking played"; empty without a sinking.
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

    /// A lone hit with no words of its own, as the sure hit is: a gash along her side.
    pub const SURE_HIT_TOLD: &str = "she struck something along her side";

    /// Each wound's words once, in their order, and the compartments holed.
    pub fn wounds_told(schedule: &Arc<SinkSchedule>) -> Option<(Vec<String>, usize)> {
        let choice = schedule.choice()?;
        let lone: Vec<_> = choice.hit.iter().cloned().collect();
        let wounds = if choice.wounds.is_empty() {
            &lone
        } else {
            &choice.wounds
        };
        let mut told: Vec<String> = Vec::new();
        for wound in wounds {
            if !wound.told.is_empty() && !told.contains(&wound.told) {
                told.push(wound.told.clone());
            }
        }

        if told.is_empty() {
            told.push(Self::SURE_HIT_TOLD.to_owned());
        }

        let damage = schedule.damage()?;
        let walls = &schedule.structure_of(0).walls;
        Some((told, damage.compartments(walls)))
    }

    pub fn founders(labels_of: &[outcome_classifier::Outcome]) -> String {
        for (label, worded) in FOUNDERS_BY.iter() {
            if labels_of.contains(label) {
                return worded.to_string();
            }
        }

        "her end untold".to_string()
    }

    /// The first piece she ends in, aft to fore, holding the cell; 0 while she does not break.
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

    /// Her worst bending as a share of her strength, where, and which way (HullGirder).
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

/// At least two digits (.NET's "00").
fn two(value: i32) -> String {
    if value < 0 {
        format!("-{:02}", value.unsigned_abs())
    } else {
        format!("{value:02}")
    }
}
