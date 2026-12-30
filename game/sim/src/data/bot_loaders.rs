//! A tier's profile from JSON (`Data/BotLoaders.cs`): every field the Godot one has, no other.

use std::sync::Arc;

use crate::ai::bot_profile::BotProfile;
use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::data_reader::DataReader;
use crate::data::json_value::{JsonKind, JsonValue};
use crate::data::rules_loaders::RulesLoaders;

pub struct BotLoaders;

impl BotLoaders {
    /// A bonus_worth kind may be a file of its own, read from `files`.
    pub fn read_bot_profile(
        value: &JsonValue,
        where_: &str,
        files: Option<&DataFiles>,
    ) -> Result<BotProfile, DataError> {
        let mut reader = DataReader::new(value, "BotProfile", where_)?;
        let mut made = BotProfile {
            difficulty: reader.read_int("difficulty")?,
            reaction_ticks: reader.read_int("reaction_ticks")?,
            think_period: reader.read_int("think_period")?,
            big_ship_zones: reader.read_int("big_ship_zones")?,
            big_ship_think_period: reader.read_int("big_ship_think_period")?,
            aim_error_deg: reader.read_double("aim_error_deg")?,
            turn_rate_deg: reader.read_double("turn_rate_deg")?,
            brace_read: reader.read_double("brace_read")?,
            charge_read: reader.read_double("charge_read")?,
            lineup_weight: reader.read_double("lineup_weight")?,
            hunt_weight: reader.read_double("hunt_weight")?,
            wander_weight: reader.read_double("wander_weight")?,
            edge_margin_m: reader.read_double("edge_margin_m")?,
            late_hunt_gain: reader.read_double("late_hunt_gain")?,
            late_margin_share: reader.read_double("late_margin_share")?,
            spar_margin_m: reader.read_double("spar_margin_m")?,
            spar_until: reader.read_double("spar_until")?,
            spar_patience_s: reader.read_double("spar_patience_s")?,
            spar_release_s: reader.read_double("spar_release_s")?,
            king_of_hill_bias: reader.read_double("king_of_hill_bias")?,
            crowd_taper: reader.read_double("crowd_taper")?,
            crowd_seats: reader.read_int("crowd_seats")?,
            exposure_weight: reader.read_double("exposure_weight")?,
            braced_exposure: reader.read_double("braced_exposure")?,
            crowd_aversion: reader.read_double("crowd_aversion")?,
            minds_its_back: reader.read_bool("minds_its_back")?,
            shove_lead: reader.read_double("shove_lead")?,
            throw_read: reader.read_double("throw_read")?,
            back_read: reader.read_double("back_read")?,
            back_reach_m: reader.read_double("back_reach_m")?,
            ambush_read: reader.read_double("ambush_read")?,
            ambush_m: reader.read_double("ambush_m")?,
            ambush_s: reader.read_double("ambush_s")?,
            inboard_weight: reader.read_double("inboard_weight")?,
            inboard_from_m: reader.read_double("inboard_from_m")?,
            throw_fear: reader.read_double("throw_fear")?,
            charge_answer: reader.read_double("charge_answer")?,
            brace_most_s: reader.read_double("brace_most_s")?,
            brace_rest_s: reader.read_double("brace_rest_s")?,
            grudge_weight: reader.read_double("grudge_weight")?,
            grudge_s: reader.read_double("grudge_s")?,
            watch_near_m: reader.read_double("watch_near_m")?,
            temper_spread: reader.read_double("temper_spread")?,
            detour_after_s: reader.read_double("detour_after_s")?,
            narrow_stair_m: reader.read_double("narrow_stair_m")?,
            mistake_rate: reader.read_double("mistake_rate")?,
            mistake_seconds: reader.read_double("mistake_seconds")?,
            heedless_lapses: reader.read_double("heedless_lapses")?,
            climb_margin_m: reader.read_double("climb_margin_m")?,
            refuge_margin_m: reader.read_double("refuge_margin_m")?,
            refuge_window_s: reader.read_double("refuge_window_s")?,
            refuge_rise_s: reader.read_double("refuge_rise_s")?,
            refuge_keep_m: reader.read_double("refuge_keep_m")?,
            refuge_from: reader.read_double("refuge_from")?,
            perch_lead: reader.read_double("perch_lead")?,
            survival_hunt_scale: reader.read_double("survival_hunt_scale")?,
            guard_range_m: reader.read_double("guard_range_m")?,
            ride_margin_m: reader.read_double("ride_margin_m")?,
            dodges_cargo: reader.read_bool("dodges_cargo")?,
            buoy_from: reader.read_double("buoy_from")?,
            buoy_weight: reader.read_double("buoy_weight")?,
            buoy_range_m: reader.read_double("buoy_range_m")?,
            steals: reader.read_bool("steals")?,
            bonus_weight: reader.read_double("bonus_weight")?,
            bonus_range_m: reader.read_double("bonus_range_m")?,
            bonus_range_hull_m: reader.read_double("bonus_range_hull_m")?,
            bonus_walk_share: reader.read_double("bonus_walk_share")?,
            bonus_margin_m: reader.read_double("bonus_margin_m")?,
            bonus_swim_m: reader.read_double("bonus_swim_m")?,
            finder_range_share: reader.read_double("finder_range_share")?,
            below_range_share: match reader.has("below_range_share") {
                true => reader.read_double("below_range_share")?,
                false => 0.0,
            },
            bonus_give_up_s: reader.read_double("bonus_give_up_s")?,
            bonus_forsake_s: reader.read_double("bonus_forsake_s")?,
            bonus_nearer_m: reader.read_double("bonus_nearer_m")?,
            bonus_by_it_m: reader.read_double("bonus_by_it_m")?,
            climb_across: reader.read_double("climb_across")?,
            ..BotProfile::default()
        };
        let worths = reader.items("bonus_worth")?;
        for (index, pair) in worths.iter().enumerate() {
            let at = reader.at_index("bonus_worth", index);
            if pair.kind != JsonKind::Array
                || pair.items.len() != 2
                || pair.items[1].kind != JsonKind::Number
            {
                return Err(DataError::new(format!(
                    "{at}: must be a kind and what it is worth"
                )));
            }

            let kind = &pair.items[0];
            if kind.kind == JsonKind::Null {
                // C# keeps it for Problems(); the sim's lists hold no None, and no tier names one.
                return Err(DataError::new(format!("{at}: names no kind")));
            }

            made.bonus_worth.push((
                Arc::new(RulesLoaders::read_bonus_kind_of(kind, &at, files)?),
                pair.items[1].number,
            ));
        }

        made.hysteresis = reader.read_double("hysteresis")?;
        made.eye_height_m = reader.read_double("eye_height_m")?;
        made.hearing_m = reader.read_double("hearing_m")?;
        made.memory_seconds = reader.read_double("memory_seconds")?;
        made.dark_sight_m = reader.read_double("dark_sight_m")?;
        reader.end()?;
        Ok(made)
    }
}
