//! The server's switches (the Unity port's `ServerArgs`); --seed never seeds the room codes.

use sim::match_choices::MatchChoices;

pub const USAGE: &str =
    "usage: last_one_dry_server [--data=DIR] [--port=N] [--bind=ADDRESS] [--matches=N] [--seed=N]";

#[derive(Clone, Debug)]
pub struct ServerArgs {
    pub data: String,
    /// 0 and "" when not given: ServerRules' port and address.
    pub port: i32,
    pub bind_address: String,
    /// 0 for no end.
    pub matches: i32,
    /// Only its seed is read; "" for none.
    pub choices: MatchChoices,
    pub help: bool,
    pub problems: Vec<String>,
}

impl Default for ServerArgs {
    fn default() -> Self {
        ServerArgs {
            data: default_data(),
            port: 0,
            bind_address: String::new(),
            matches: 0,
            choices: MatchChoices::new(),
            help: false,
            problems: Vec::new(),
        }
    }
}

/// Beside the executable (a shipped server's, the image's), else this checkout's.
pub fn default_data() -> String {
    shoal_paths::find("data", concat!(env!("CARGO_MANIFEST_DIR"), "/../../data"))
        .to_string_lossy()
        .into_owned()
}

impl ServerArgs {
    pub fn parse<S: AsRef<str>>(args: &[S]) -> ServerArgs {
        let mut parsed = ServerArgs::default();
        let mut rest = args.iter().map(AsRef::as_ref);
        while let Some(arg) = rest.next() {
            let (key, given) = match arg.split_once('=') {
                Some((key, value)) => (key, Some(value.to_string())),
                None => (arg, None),
            };
            let valued = ["--data", "--port", "--bind", "--matches", "--seed"].contains(&key);
            let value = match given {
                Some(value) => value,
                None if valued => rest.next().unwrap_or_default().to_string(),
                None => String::new(),
            };
            match key {
                "--data" => parsed.data = value,
                "--port" => parsed.port = parsed.number(key, &value, 1, 65535),
                "--bind" => parsed.bind_address = value,
                "--matches" => parsed.matches = parsed.number(key, &value, 0, i32::MAX),
                "--seed" => parsed.choices = parsed.choices.with_seed(&value),
                "--help" | "-h" => parsed.help = true,
                _ => parsed.problems.push(format!("unknown argument: {arg}")),
            }
        }

        let seed_problems = parsed.choices.seed_problems();
        parsed.problems.extend(seed_problems);
        parsed
    }

    /// Digits alone, no sign; else a problem, and 0.
    fn number(&mut self, key: &str, value: &str, least: i32, most: i32) -> i32 {
        let digits = !value.is_empty() && value.chars().all(|digit| digit.is_ascii_digit());
        match value.parse::<i32>() {
            Ok(number) if digits && (least..=most).contains(&number) => number,
            _ => {
                self.problems.push(format!(
                    "{key}: {value} is not a whole number from {least} to {most}"
                ));
                0
            }
        }
    }
}
