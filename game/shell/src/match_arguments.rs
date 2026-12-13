//! The game's command line; online flags are not read (ADR 0001), unknown ones passed over.

use std::collections::BTreeSet;

use drawing::dusk;
use sim::byte_cursor::Variant;
use sim::match_choices::MatchChoices;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObserverSide {
    #[default]
    Starboard,
    Port,
}

impl ObserverSide {
    pub fn named(name: &str) -> Option<ObserverSide> {
        match name.trim().to_lowercase().as_str() {
            "starboard" => Some(ObserverSide::Starboard),
            "port" => Some(ObserverSide::Port),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MatchArguments {
    pub choices: MatchChoices,
    /// By name ("--seed").
    pub given: BTreeSet<String>,
    pub data: String,
    /// A capture run's stations.
    pub capture: String,
    /// Seconds; -1 for none.
    pub bench: f64,
    pub replay: String,
    /// Seconds into the match; -1 for none.
    pub late: f64,
    /// Seconds to hold the menu; -1 for none.
    pub menu: f64,
    pub play: String,
    pub language: String,
    pub time: String,
    pub settings: String,
    pub shots: String,
    pub start_at: i32,
    pub capsules: bool,
    pub observer: bool,
    pub observer_side: ObserverSide,
    /// Her cells drawn over the observer's view.
    pub observer_cells: bool,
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

/// C#'s `int.TryParse`: 0 where it is no number.
fn whole(value: &str) -> i32 {
    value.trim().parse().unwrap_or(0)
}

fn number(value: &str) -> f64 {
    value.trim().parse().unwrap_or(0.0)
}

impl MatchArguments {
    /// The program's own name among them is passed over.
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
                        parsed.warnings.push(format!(
                            "--time takes afternoon, dusk or night, not {value}"
                        ));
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

    pub fn has(&self, name: &str) -> bool {
        self.given.contains(name)
    }

    /// MatchChoices.Fields.
    pub fn choice_fields(&self) -> Vec<(String, Variant)> {
        self.choices.fields()
    }
}
