//! The game's command line (the Unity game's MatchArguments): the match's choices, and how
//! the run goes — a replay to watch, a capture or a bench, the menu held, the language, the
//! time of day, the settings folder, the observer camera. The online flags are not read (ADR
//! 0001). An argument the game does not know is passed over.

use std::collections::BTreeSet;

use drawing::dusk;
use sim::byte_cursor::Variant;
use sim::match_choices::MatchChoices;

/// Which beam the observer camera watches from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObserverSide {
    /// Her starboard beam.
    #[default]
    Starboard,
    /// Her port beam.
    Port,
}

impl ObserverSide {
    /// The side a name says: "starboard" or "port"; `None` for anything else.
    pub fn named(name: &str) -> Option<ObserverSide> {
        match name.trim().to_lowercase().as_str() {
            "starboard" => Some(ObserverSide::Starboard),
            "port" => Some(ObserverSide::Port),
            _ => None,
        }
    }
}

/// The command line, read.
#[derive(Clone, Debug)]
pub struct MatchArguments {
    /// The match's choices: `--seed`, `--ship`, `--seats`, `--fast`, `--goal`, `--bonuses`, `--scenario`, `--watch`.
    pub choices: MatchChoices,
    /// Every flag given, by name ("--seed").
    pub given: BTreeSet<String>,
    /// `--data`: the data folder.
    pub data: String,
    /// `--capture`: a capture run's stations.
    pub capture: String,
    /// `--bench`: seconds to benchmark; -1 for none.
    pub bench: f64,
    /// `--replay`: a replay to watch.
    pub replay: String,
    /// `--late`: seconds into the match to start at; -1 for none.
    pub late: f64,
    /// `--menu`: seconds to hold the menu; -1 for none.
    pub menu: f64,
    /// `--play`: what to play straight away.
    pub play: String,
    /// `--language`: the run's language.
    pub language: String,
    /// `--time`: the time of day.
    pub time: String,
    /// `--settings`: the settings folder.
    pub settings: String,
    /// `--shots`: where a capture's pictures go.
    pub shots: String,
    /// `--start-at`: the station a capture starts at.
    pub start_at: i32,
    /// `--capsules`: the bodies as capsules.
    pub capsules: bool,
    /// `--observer`: the observer camera.
    pub observer: bool,
    /// `--observer-side`: its beam.
    pub observer_side: ObserverSide,
    /// `--observer-cells`: her cells drawn over the observer's view.
    pub observer_cells: bool,
    /// What was wrong with the flags read, as warnings.
    pub warnings: Vec<String>,
}

impl Default for MatchArguments {
    fn default() -> MatchArguments {
        MatchArguments {
            choices: MatchChoices::new(),
            given: BTreeSet::new(),
            data: String::new(),
            capture: String::new(),
            bench: -1.0,
            replay: String::new(),
            late: -1.0,
            menu: -1.0,
            play: String::new(),
            language: String::new(),
            time: String::new(),
            settings: String::new(),
            shots: String::new(),
            start_at: 1,
            capsules: false,
            observer: false,
            observer_side: ObserverSide::Starboard,
            observer_cells: false,
            warnings: Vec::new(),
        }
    }
}

/// C#'s `int.TryParse`: the number, or 0 where it is none.
fn whole(value: &str) -> i32 {
    value.trim().parse().unwrap_or(0)
}

/// C#'s `double.TryParse`: the number, or 0 where it is none.
fn number(value: &str) -> f64 {
    value.trim().parse().unwrap_or(0.0)
}

impl MatchArguments {
    /// The arguments of a command line (the program's own name among them is passed over).
    pub fn parse<S: AsRef<str>>(args: &[S]) -> MatchArguments {
        let mut parsed = MatchArguments::default();
        for arg in args {
            let arg = arg.as_ref();
            let (name, value) = match arg.find('=') {
                Some(cut) => (&arg[..cut], &arg[cut + 1..]),
                None => (arg, ""),
            };
            let on = value != "0";
            let choices = &mut parsed.choices;
            match name {
                "--seed" => choices.seed_text = value.to_string(),
                "--ship" => choices.ship = value.to_string(),
                "--seats" => choices.seats = whole(value),
                "--fast" => choices.fast = on,
                "--goal" => choices.goal = value.to_string(),
                "--bonuses" => choices.bonuses = on,
                "--scenario" => choices.scenario = value.to_string(),
                "--watch" => choices.watch = on,
                "--data" => parsed.data = value.to_string(),
                "--replay" => parsed.replay = value.to_string(),
                "--capture" => parsed.capture = value.to_string(),
                "--capsules" => parsed.capsules = on,
                "--shots" => parsed.shots = value.to_string(),
                "--observer" => parsed.observer = on,
                "--observer-side" => {
                    let side = ObserverSide::named(value);
                    if side.is_none() {
                        parsed.warnings.push(format!(
                            "--observer-side takes starboard or port, not {value}"
                        ));
                    }
                    parsed.observer_side = side.unwrap_or_default();
                }
                "--observer-cells" => parsed.observer_cells = on,
                "--language" => parsed.language = value.to_string(),
                "--time" => {
                    if dusk::parse(Some(value)).is_none() {
                        parsed
                            .warnings
                            .push(format!("--time takes afternoon, dusk or night, not {value}"));
                    }
                    parsed.time = value.to_string();
                }
                "--settings" => parsed.settings = value.to_string(),
                "--play" => parsed.play = value.to_string(),
                "--start-at" => parsed.start_at = whole(value),
                "--late" => parsed.late = number(value),
                "--bench" => parsed.bench = number(value),
                "--menu" => parsed.menu = number(value),
                _ => continue,
            }
            parsed.given.insert(name.to_string());
        }
        parsed
    }

    /// Whether a flag was given.
    pub fn has(&self, name: &str) -> bool {
        self.given.contains(name)
    }

    /// The choices as the menu's fields hold them, by name (MatchChoices.Fields).
    pub fn choice_fields(&self) -> Vec<(String, Variant)> {
        self.choices.fields()
    }
}
