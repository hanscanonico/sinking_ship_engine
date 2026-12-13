//! The loaders of the net layer's rules (`data/net`; the Unity port's `Data/NetLoaders.cs`).

use crate::net_rules::NetRules;
use crate::room_choices::TIMES;
use crate::server_rules::ServerRules;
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

    pub fn read_server_rules(value: &JsonValue, where_: &str) -> Result<ServerRules, DataError> {
        let mut reader = DataReader::new(value, "ServerRules", where_)?;
        let made = ServerRules {
            port: reader.read_int("port")?,
            bind_address: reader.read_string("bind_address")?,
            default_server_url: reader.read_string("default_server_url")?,
            headless_fps: reader.read_int("headless_fps")?,
            max_connections: reader.read_int("max_connections")?,
            max_rooms: reader.read_int("max_rooms")?,
            players_per_room: reader.read_int("players_per_room")?,
            name_length: reader.read_int("name_length")?,
            room_attempts: reader.read_int("room_attempts")?,
            attempt_refill: reader.read_double("attempt_refill")?,
            starts_per_second: reader.read_int("starts_per_second")?,
            start_cooldown: reader.read_double("start_cooldown")?,
            max_bakes: if value.field("max_bakes").is_some() {
                reader.read_int("max_bakes")?
            } else {
                ServerRules::DEFAULT_MAX_BAKES
            },
            packet_bytes: reader.read_int("packet_bytes")?,
            packets_per_second: reader.read_int("packets_per_second")?,
            outbound_backlog: reader.read_int("outbound_backlog")?,
            handshake_timeout: reader.read_double("handshake_timeout")?,
            hello_timeout: reader.read_double("hello_timeout")?,
            lobby_timeout: reader.read_double("lobby_timeout")?,
            idle_room_timeout: reader.read_double("idle_room_timeout")?,
            silence_timeout: reader.read_double("silence_timeout")?,
            load_timeout: reader.read_double("load_timeout")?,
            quick_wait: reader.read_double("quick_wait")?,
            finished_linger: reader.read_double("finished_linger")?,
            refusal_linger: reader.read_double("refusal_linger")?,
            ping_interval: reader.read_double("ping_interval")?,
            log_interval: reader.read_double("log_interval")?,
            fast: reader.read_bool("fast")?,
            bonuses: reader.read_bool("bonuses")?,
            // Ours (ADR 0118): the reference has neither, its quick games on its one ship.
            quick_ships: if value.field("quick_ships").is_some() {
                reader.read_strings("quick_ships")?
            } else {
                Vec::new()
            },
            time_of_day: if value.field("time_of_day").is_some() {
                reader.read_string("time_of_day")?
            } else {
                TIMES[0].to_string()
            },
            heavy_ships: if value.field("heavy_ships").is_some() {
                reader.read_strings("heavy_ships")?
            } else {
                Vec::new()
            },
            max_heavy_rooms: if value.field("max_heavy_rooms").is_some() {
                reader.read_int("max_heavy_rooms")?
            } else {
                0
            },
        };

        // The reference's rules of a timeline sent a page at a time: none is (ADR 0118).
        for unsent in ["timeline_lead", "timeline_bytes_per_beat"] {
            if value.field(unsent).is_some() {
                reader.skip(unsent)?;
            }
        }

        reader.end()?;
        Ok(made)
    }
}
