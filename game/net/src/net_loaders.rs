//! The loaders of the net layer's rules (`data/net`; the Unity port's `Data/NetLoaders.cs`).

use crate::net_rules::NetRules;
use sim::data::{DataError, DataReader, JsonValue};

pub struct NetLoaders;

impl NetLoaders {
    pub fn read_net_rules(value: &JsonValue, where_: &str) -> Result<NetRules, DataError> {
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
}
