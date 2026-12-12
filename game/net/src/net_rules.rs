//! How the match travels between a host and its clients (D11; the Unity port's `NetRules`),
//! authored in seconds and converted to ticks by `Ticks`; the numbers live in
//! `data/net/net.json`. A client over an instant wire needs no lead and no interpolation delay.

use crate::net_loaders::NetLoaders;
use sim::data::{DataError, DataFiles};
use sim::ticks::Ticks;

/// A rule's number as the match's hash describes it (C#'s boxed `object` in `Fields`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RuleValue {
    Int(i32),
    Double(f64),
    Bool(bool),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetRules {
    /// Ticks between two snapshots the host sends each client.
    pub snapshot_interval: i32,
    /// How far behind the newest snapshot a client draws the seats it does not play: enough
    /// to hold a late or a lost snapshot.
    pub interp_delay: f64,
    /// How many ticks of frames each input packet carries, the newest last — and how many
    /// snapshots back the events in each snapshot reach — so a lost packet costs nothing.
    pub input_redundancy: i32,
    /// How early a client's frame should reach the host before its tick is stepped, and how
    /// much earlier than that it may come (`lead_slack`): the client keeps its lead in that band.
    pub lead_buffer: f64,
    /// The band past `lead_buffer` a frame may come early by.
    pub lead_slack: f64,
    /// The farthest a client predicts past the newest snapshot it holds; beyond it, its own
    /// seat waits for the host.
    pub prediction_cap: f64,
    /// The longest a client goes on trusting its prediction without resetting it to a
    /// snapshot: a bound on whatever drift no check catches.
    pub trust_limit: f64,
    /// How long the scene takes to draw away a correction to the local seat's predicted
    /// position (D12): presentation only, never the sim's.
    pub correction_time: f64,
}

impl NetRules {
    pub const RULES_PATH: &'static str = "net/net.json";

    /// The net rules of the data folder at a path.
    pub fn load_default(data_root: &str) -> Result<NetRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::RULES_PATH)?;
        NetLoaders::read_net_rules(&value, Self::RULES_PATH)
    }

    /// A copy of the rules, for a test to change without changing the loaded ones.
    pub fn copy(&self) -> NetRules {
        self.clone()
    }

    /// Every field by its Godot name with its value, in declaration order: what the match's
    /// hash describes (`WireCodec::match_hash`), where Godot walks the property list.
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
