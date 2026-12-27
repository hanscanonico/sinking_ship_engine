//! Unity's `NetRules` (D11): authored in seconds in `data/net/net.json`, stepped in ticks.

use sim::data::{DataError, DataFiles, DataReader, JsonValue};
use sim::ticks::Ticks;

/// C#'s boxed `object` in `Fields`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RuleValue {
    Int(i32),
    Double(f64),
    Bool(bool),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetRules {
    /// Ticks.
    pub snapshot_interval: i32,
    /// Behind the newest snapshot, enough to ride out a late or a lost one.
    pub interp_delay: f64,
    /// Ticks a packet's frames and a snapshot's events reach back, so a loss costs nothing.
    pub input_redundancy: i32,
    pub lead_buffer: f64,
    /// The band past `lead_buffer` a frame may come early by.
    pub lead_slack: f64,
    /// Beyond it, the client's own seat waits for the host.
    pub prediction_cap: f64,
    /// A bound on whatever drift no check catches.
    pub trust_limit: f64,
    /// Presentation only, never the sim's (D12).
    pub correction_time: f64,
}

impl NetRules {
    pub const RULES_PATH: &'static str = "net/net.json";

    pub fn read(value: &JsonValue, where_: &str) -> Result<NetRules, DataError> {
        let mut reader = DataReader::new(value, "NetRules", where_)?;
        let made = NetRules {
            snapshot_interval: reader.read_int("snapshot_interval")?,
            interp_delay: reader.read_double("interp_delay")?,
            input_redundancy: reader.read_int("input_redundancy")?,
            lead_buffer: reader.read_double("lead_buffer")?,
            lead_slack: reader.read_double("lead_slack")?,
            prediction_cap: reader.read_double("prediction_cap")?,
            trust_limit: reader.read_double("trust_limit")?,
            correction_time: reader.read_double("correction_time")?,
        };
        reader.end()?;
        Ok(made)
    }

    pub fn load_default(data_root: &str) -> Result<NetRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::RULES_PATH)?;
        Self::read(&value, Self::RULES_PATH)
    }

    pub fn copy(&self) -> NetRules {
        self.clone()
    }

    /// What `WireCodec::match_hash` describes, in Godot's property-list order.
    pub fn fields(&self) -> Vec<(&'static str, RuleValue)> {
        vec![
            ("snapshot_interval", RuleValue::Int(self.snapshot_interval)),
            ("interp_delay", RuleValue::Double(self.interp_delay)),
            ("input_redundancy", RuleValue::Int(self.input_redundancy)),
            ("lead_buffer", RuleValue::Double(self.lead_buffer)),
            ("lead_slack", RuleValue::Double(self.lead_slack)),
            ("prediction_cap", RuleValue::Double(self.prediction_cap)),
            ("trust_limit", RuleValue::Double(self.trust_limit)),
            ("correction_time", RuleValue::Double(self.correction_time)),
        ]
    }

    pub fn interp_ticks(&self) -> i32 {
        Ticks::from_seconds(self.interp_delay)
    }

    pub fn lead_ticks(&self) -> i32 {
        Ticks::from_seconds(self.lead_buffer)
    }

    pub fn slack_ticks(&self) -> i32 {
        Ticks::from_seconds(self.lead_slack)
    }

    pub fn prediction_cap_ticks(&self) -> i32 {
        Ticks::from_seconds(self.prediction_cap)
    }

    pub fn trust_ticks(&self) -> i32 {
        Ticks::from_seconds(self.trust_limit)
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.snapshot_interval < 1 {
            found.push("net: snapshot_interval must be at least 1".to_string());
        }

        if self.input_redundancy < 1 {
            found.push("net: input_redundancy must be at least 1".to_string());
        }

        let lengths = [
            ("interp_delay", self.interp_delay),
            ("lead_buffer", self.lead_buffer),
            ("lead_slack", self.lead_slack),
            ("correction_time", self.correction_time),
            ("trust_limit", self.trust_limit),
        ];
        for (key, value) in lengths {
            if value < 0.0 {
                found.push(format!("net: {key} must not be negative"));
            }
        }

        // A seat drawn from older snapshots than the host sends would wait on every one.
        if self.interp_ticks() < self.snapshot_interval {
            found.push("net: interp_delay must cover snapshot_interval".to_string());
        }

        if self.slack_ticks() < 1 {
            found.push("net: lead_slack must be at least a tick".to_string());
        }

        if self.prediction_cap_ticks() <= self.lead_ticks() + self.slack_ticks() {
            found.push("net: prediction_cap must be beyond lead_buffer and lead_slack".to_string());
        }

        // Shorter, every snapshot would reset the prediction: trust turned off unsaid.
        if self.trust_ticks() < self.snapshot_interval {
            found.push("net: trust_limit must cover snapshot_interval".to_string());
        }

        found
    }
}
