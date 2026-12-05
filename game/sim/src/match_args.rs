//! The arguments a headless match takes, and the engine-free part of running one (the C#
//! `sim/Match` tool: `MatchArgs.cs` and `RunMatch.cs`), shared by the tests and the game's
//! headless runner:
//!   --seed=N  --seats=N  --ship=NAME  --scenario=NAME  --stop=MM:SS  --hit=PATH|NAME  --fast[=0]
//!   --goal=last_standing|survival  --bonuses[=0]  --seconds=S
//!   --data=FOLDER  --fixtures=FOLDER
//! --seed, --seats, --ship, --scenario, --hit, --fast, --goal and --bonuses are the match
//! choices (MatchChoices), each one not given the match data's; --stop (or --seconds, in
//! seconds) is the match time a run is stopped at and reported unfinished. The part of the
//! Godot game's MatchArgs (scenes/match/match_args.gd) a headless match reads, and two
//! arguments of the sim's own: the Data folder the match plays from, and the folder a tool's
//! test fixtures lie in (MatchChoices.Fixtures).
//!
//! RunMatch's `Main` — its wall-clock timings, allocation counts, shape warming on a thread and
//! console output — is the runner's own and is not here: the sim has no clock (CLAUDE.md).

use crate::ai::bot_input_source::BotInputSource;
use crate::ai::bot_profile::BotProfile;
use crate::match_choices::MatchChoices;
use crate::match_config::MatchConfig;
use crate::match_rules::MatchRules;
use crate::match_runner::MatchRunner;
use crate::match_sim::MatchSim;
use crate::match_transcript::MatchTranscript;
use std::sync::Arc;

/// The arguments a headless match takes (C#'s `SinkingShip.Match.MatchArgs`).
#[derive(Clone, Debug)]
pub struct MatchArgs {
    /// The match choices --ship, --seats, --seed, --fast, --goal, --bonuses, --scenario and --hit made.
    pub choices: MatchChoices,
    /// Whether --fast or --fast=0 chose the pace, rather than leaving it to who plays.
    pub pace_given: bool,
    /// How much match time a headless run may take before it stops, unfinished (STOP=, --seconds).
    pub seconds: f64,
    /// The Data folder the match plays from (--data).
    pub data: String,
    /// The arguments nothing here reads, each as it was given.
    pub unknown: Vec<String>,
}

impl Default for MatchArgs {
    fn default() -> Self {
        MatchArgs {
            choices: MatchChoices::new(),
            pace_given: false,
            seconds: 900.0,
            data: "Data".to_string(),
            unknown: Vec::new(),
        }
    }
}

impl MatchArgs {
    /// The seconds a text says: mm:ss, h:mm:ss or plain seconds.
    pub fn clock_seconds(text: &str) -> f64 {
        let mut seconds = 0.0;
        for part in text.split(':') {
            seconds = (seconds * 60.0) + Self::to_float(part);
        }

        seconds
    }

    pub fn parse<S: AsRef<str>>(args: &[S]) -> MatchArgs {
        let mut parsed = MatchArgs::default();
        for arg in args {
            let arg = arg.as_ref();
            let (name, value) = match arg.find('=') {
                Some(cut) => (&arg[..cut], &arg[cut + 1..]),
                None => (arg, ""),
            };
            match name {
                "--seed" => parsed.choices.seed_text = value.to_string(),
                "--seats" => parsed.choices.seats = Self::to_int(value),
                "--ship" => parsed.choices.ship = value.to_string(),
                "--scenario" => parsed.choices.scenario = value.to_string(),
                "--seconds" => parsed.seconds = Self::to_float(value),
                "--stop" => parsed.seconds = Self::clock_seconds(value),
                "--hit" => parsed.choices.hit = value.to_string(),
                "--fast" => {
                    parsed.choices.fast = value != "0";
                    parsed.pace_given = true;
                }
                "--goal" => parsed.choices.goal = value.to_string(),
                "--bonuses" => parsed.choices.bonuses = value != "0",
                "--data" => parsed.data = value.to_string(),
                "--fixtures" => parsed.choices.fixtures = value.to_string(),
                _ => parsed.unknown.push(arg.to_string()),
            }
        }

        parsed
    }

    /// A text's whole number as the Godot engine reads one: its digits, whatever stands between them, up to the first point, with its sign; 0 for none.
    pub fn to_int(text: &str) -> i32 {
        let mut number: i64 = 0;
        let mut negative = false;
        let mut any = false;
        // C# walks UTF-16 chars; every char compared here is ASCII, so chars do as well.
        for glyph in text.chars() {
            if glyph == '.' {
                break;
            }

            if glyph.is_ascii_digit() {
                number = (number * 10) + (glyph as i64 - '0' as i64);
                any = true;
                if number > i32::MAX as i64 {
                    return if negative { i32::MIN } else { i32::MAX };
                }
            } else if glyph == '-' && !any {
                negative = true;
            }
        }

        (if negative { -number } else { number }) as i32
    }

    /// A text's number, read as far as it is one; 0 for none.
    pub fn to_float(text: &str) -> f64 {
        let mut number = String::new();
        let mut point = false;
        for glyph in text.trim().chars() {
            let digit = glyph.is_ascii_digit();
            let sign = (glyph == '-' || glyph == '+') && number.is_empty();
            let dot = glyph == '.' && !point;
            if !digit && !sign && !dot {
                break;
            }

            point = point || dot;
            number.push(glyph);
        }

        // .NET's NumberStyles.Float reads "5." and ".5" as Rust does, and refuses "", "-" and
        // "." as Rust does.
        number.parse::<f64>().unwrap_or(0.0)
    }
}

/// The engine-free part of the headless match tool (C#'s `SinkingShip.Match.RunMatch`).
pub struct RunMatch;

impl RunMatch {
    /// The seed a headless match plays when none is given.
    pub const DEFAULT_SEED: i64 = 1701;

    /// The choices the arguments made, seeded DefaultSeed when they named no seed.
    pub fn choices(args: &MatchArgs) -> MatchChoices {
        let chosen = &args.choices;
        if !chosen.seed_text.is_empty() {
            chosen.clone()
        } else {
            chosen.with_seed(&Self::DEFAULT_SEED.to_string())
        }
    }

    /// The match the arguments make from their Data folder's default match, or none, with
    /// every reason why in problems. (C# throws where the match data does not load; here
    /// that is a problem too.)
    pub fn chosen_config(args: &MatchArgs, problems: &mut Vec<String>) -> Option<Arc<MatchConfig>> {
        let mut chosen = Self::choices(args);
        let match_rules = match MatchRules::load(&args.data, MatchRules::DEFAULT_PATH) {
            Ok(rules) => Arc::new(rules),
            Err(error) => {
                problems.push(error.to_string());
                return None;
            }
        };
        problems.extend(chosen.problems(&match_rules));
        if problems.is_empty() {
            let config = chosen.config(&match_rules, None).expect("a match");
            problems.extend(config.problems());
            if problems.is_empty() {
                return Some(config);
            }
        }

        None
    }

    /// A runner of a config's match, every seat a bot of its tier.
    pub fn bots_only(config: &Arc<MatchConfig>) -> MatchRunner {
        Self::bots_only_sim(MatchSim::create(config))
    }

    /// A runner of a sim's match, every seat a bot of its config's tier.
    pub fn bots_only_sim(sim: MatchSim) -> MatchRunner {
        let config = Arc::clone(&sim.config);
        let profile = BotProfile::for_tier(&config.data_root, &config.bot_tier)
            .expect("the bot profiles")
            .expect("the match's bot tier");
        let sources = BotInputSource::fill(&config, &Arc::new(profile), 0);
        MatchRunner::new(sim, sources)
    }

    /// A runner's match stepped to its end or to maxTicks, as a transcript in the Godot game's
    /// format; each tick's trace line (Traced) appended to trace when one is given, and
    /// before_step called before every step.
    pub fn transcript(
        runner: &mut MatchRunner,
        max_ticks: i32,
        mut trace: Option<&mut String>,
        mut before_step: Option<&mut dyn FnMut(&mut MatchRunner)>,
    ) -> String {
        let mut told = MatchTranscript::new();
        told.hit(&runner.sim.schedule);
        told.goal(&runner.sim.config);
        told.bonuses(&runner.sim.config);
        while !runner.is_over() && runner.tick() < max_ticks {
            if let Some(before) = before_step.as_mut() {
                before(runner);
            }

            let events = runner.step();
            told.add(&events);
            if let Some(trace) = trace.as_mut() {
                trace.push_str(&Self::traced(runner));
            }
        }

        told.finish(runner);
        told.text()
    }

    /// A tick's trace line: the tick, the running digest's first sixteen digits, and every seat's frame.
    pub fn traced(runner: &MatchRunner) -> String {
        let mut line = String::new();
        line.push_str(&runner.tick().to_string());
        line.push(' ');
        line.push_str(&runner.digest.hex()[..16]);
        for seat in 0..runner.sim.config.seats {
            let frame = runner
                .input_log
                .frame(runner.tick() - 1, seat)
                .expect("a frame recorded");
            line.push_str(&format!(
                " {},{},{},{}",
                frame.move_.x, frame.move_.y, frame.buttons, frame.look_yaw
            ));
        }

        line.push('\n');
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_set_the_choices_and_keep_what_they_do_not_read() {
        let args = MatchArgs::parse(&[
            "--seed=7",
            "--seats=3",
            "--ship=trawler",
            "--fast",
            "--bonuses=0",
            "--stop=1:30",
            "--trace=x",
        ]);
        assert_eq!(args.choices.seed_text, "7");
        assert_eq!(args.choices.seats, 3);
        assert_eq!(args.choices.ship, "trawler");
        assert!(args.choices.fast && args.pace_given);
        assert!(!args.choices.bonuses);
        assert_eq!(args.seconds, 90.0);
        assert_eq!(args.unknown, vec!["--trace=x"]);
        assert_eq!(
            MatchArgs::parse::<&str>(&[]).seconds,
            900.0,
            "fifteen minutes"
        );
        assert_eq!(RunMatch::choices(&args).seed_text, "7");
    }

    #[test]
    fn numbers_read_as_the_godot_engine_reads_them() {
        assert_eq!(MatchArgs::to_int("12"), 12);
        assert_eq!(
            MatchArgs::to_int("-1a2.9"),
            -12,
            "the digits up to the point"
        );
        assert_eq!(MatchArgs::to_int("x"), 0);
        assert_eq!(MatchArgs::to_int("99999999999"), i32::MAX);
        assert_eq!(MatchArgs::to_float(" 2.5s"), 2.5);
        assert_eq!(MatchArgs::to_float("-.5"), -0.5);
        assert_eq!(MatchArgs::to_float("5."), 5.0);
        assert_eq!(MatchArgs::to_float("-"), 0.0);
        assert_eq!(MatchArgs::clock_seconds("1:02:03"), 3723.0);
    }
}
