//! A match's rules from JSON (`Data/RulesLoaders.cs`): every field the Godot class has, no other.

use std::path::Path;
use std::sync::Arc;

use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::data_reader::DataReader;
use crate::data::json_value::JsonValue;
use crate::data::ship_loaders::ShipLoaders;
use crate::data::sinking_loaders::SinkingLoaders;
use crate::index_rules::IndexRules;
use crate::match_rules::MatchRules;
use crate::prop_kinds::PropKinds;
use crate::replay_rules::ReplayRules;

pub struct RulesLoaders;

impl RulesLoaders {
    pub fn read_brawl_rules(value: &JsonValue, where_: &str) -> Result<BrawlRules, DataError> {
        let mut reader = DataReader::new(value, "BrawlRules", where_)?;
        let mut made = BrawlRules {
            walk_speed: reader.read_double("walk_speed")?,
            ground_accel: reader.read_double("ground_accel")?,
            ground_friction: reader.read_double("ground_friction")?,
            body_radius: reader.read_double("body_radius")?,
            body_give: reader.read_double("body_give")?,
            fast_radii: reader.read_double("fast_radii")?,
            fine_step: reader.read_double("fine_step")?,
            rail_near: reader.read_bool("rail_near")?,
            corner_rest: reader.read_double("corner_rest")?,
            foot_round: reader.read_double("foot_round")?,
            end_bevel: reader.read_double("end_bevel")?,
            backed_reach: reader.read_double("backed_reach")?,
            outlast_a_piece: reader.read_bool("outlast_a_piece")?,
            body_height: reader.read_double("body_height")?,
            gravity: reader.read_double("gravity")?,
            body_restitution: reader.read_double("body_restitution")?,
            body_impact_speed: reader.read_double("body_impact_speed")?,
            shove_windup: reader.read_double("shove_windup")?,
            shove_active: reader.read_double("shove_active")?,
            shove_recovery: reader.read_double("shove_recovery")?,
            shove_reach: reader.read_double("shove_reach")?,
            shove_cone_deg: reader.read_double("shove_cone_deg")?,
            autoaim_cone_deg: reader.read_double("autoaim_cone_deg")?,
            knockback: reader.read_double("knockback")?,
            restagger_mult: reader.read_double("restagger_mult")?,
            recoil: reader.read_double("recoil")?,
            stagger: reader.read_double("stagger")?,
            stagger_guard: reader.read_double("stagger_guard")?,
            hitstop: reader.read_double("hitstop")?,
            hitstop_charged: reader.read_double("hitstop_charged")?,
            hitstop_braced: reader.read_double("hitstop_braced")?,
            stagger_friction: reader.read_double("stagger_friction")?,
            grab_reach: reader.read_double("grab_reach")?,
            grab_cone_deg: reader.read_double("grab_cone_deg")?,
            grab_buffer: reader.read_double("grab_buffer")?,
            slam_speed: reader.read_double("slam_speed")?,
            mount_control: reader.read_double("mount_control")?,
            fall_over_speed: reader.read_double("fall_over_speed")?,
            grab_touching: reader.read_bool("grab_touching")?,
            grip_angle_deg: reader.read_double("grip_angle_deg")?,
            slide_friction: reader.read_double("slide_friction")?,
            vault_speed: reader.read_double("vault_speed")?,
            vault_lift: reader.read_double("vault_lift")?,
            railing_height: reader.read_double("railing_height")?,
            stand_limit_deg: reader.read_double("stand_limit_deg")?,
            brace_holds_to: reader.read_double("brace_holds_to")?,
            scramble_and_hang: reader.read_bool("scramble_and_hang")?,
            scramble_pace_low: reader.read_double("scramble_pace_low")?,
            scramble_pace_high: reader.read_double("scramble_pace_high")?,
            scramble_drain: reader.read_double("scramble_drain")?,
            hang_slide: reader.read_double("hang_slide")?,
            hang_reach: reader.read_double("hang_reach")?,
            hang_speed: reader.read_double("hang_speed")?,
            hang_drain: reader.read_double("hang_drain")?,
            pull_up_press: reader.read_double("pull_up_press")?,
            pull_up_onto: reader.read_double("pull_up_onto")?,
            wet_grip: reader.read_double("wet_grip")?,
            step_height: reader.read_double("step_height")?,
            fall_stagger_per_m: reader.read_double("fall_stagger_per_m")?,
            jump_height: reader.read_double("jump_height")?,
            air_control: reader.read_double("air_control")?,
            jump_cost: reader.read_double("jump_cost")?,
            crawl_height: reader.read_double("crawl_height")?,
            crawl_speed: reader.read_double("crawl_speed")?,
            brace_reduction: reader.read_double("brace_reduction")?,
            brace_arc_deg: reader.read_double("brace_arc_deg")?,
            brace_drain: reader.read_double("brace_drain")?,
            charge_threshold: reader.read_double("charge_threshold")?,
            charge_full: reader.read_double("charge_full")?,
            charged_knockback: reader.read_double("charged_knockback")?,
            charge_walk: reader.read_double("charge_walk")?,
            charge_cost: reader.read_double("charge_cost")?,
            stamina_max: reader.read_double("stamina_max")?,
            stamina_regen: reader.read_double("stamina_regen")?,
            stamina_regen_delay: reader.read_double("stamina_regen_delay")?,
            swim_speed: reader.read_double("swim_speed")?,
            swim_depth: reader.read_double("swim_depth")?,
            dunk_drag: reader.read_double("dunk_drag")?,
            dunk_depth: reader.read_double("dunk_depth")?,
            float_speed: reader.read_double("float_speed")?,
            wade_depth: reader.read_double("wade_depth")?,
            stand_depth: reader.read_double("stand_depth")?,
            wade_speed: reader.read_double("wade_speed")?,
            wade_speed_deep: reader.read_double("wade_speed_deep")?,
            current_least_flow: reader.read_double("current_least_flow")?,
            current_reach: reader.read_double("current_reach")?,
            current_least: reader.read_double("current_least")?,
            current_wade_share: reader.read_double("current_wade_share")?,
            topple_hv: reader.read_double("topple_hv")?,
            pour_topple: reader.read_double("pour_topple")?,
            blast_time: reader.read_double("blast_time")?,
            blast_reach: reader.read_double("blast_reach")?,
            blast_speed: reader.read_double("blast_speed")?,
            blast_full_air: reader.read_double("blast_full_air")?,
            breath_meter: reader.read_double("breath_meter")?,
            breath_regen: reader.read_double("breath_regen")?,
            cold_meter: reader.read_double("cold_meter")?,
            cold_regen: reader.read_double("cold_regen")?,
            soak_dries: reader.read_double("soak_dries")?,
            soak_slow: reader.read_double("soak_slow")?,
            soak_chill: reader.read_double("soak_chill")?,
            soak_slide: reader.read_double("soak_slide")?,
            pocket_cold_rate: reader.read_double("pocket_cold_rate")?,
            climb_reach: reader.read_double("climb_reach")?,
            climb_time: reader.read_double("climb_time")?,
            ladder_speed: reader.read_double("ladder_speed")?,
            climb_penalty: reader.read_double("climb_penalty")?,
            credit_window: reader.read_double("credit_window")?,
            body_mass: reader.read_double("body_mass")?,
            crate_impact_speed: reader.read_double("crate_impact_speed")?,
            crate_restitution: reader.read_double("crate_restitution")?,
            crate_knockback: reader.read_double("crate_knockback")?,
            crate_brace_reduction: reader.read_double("crate_brace_reduction")?,
            railing_hp: reader.read_double("railing_hp")?,
            railing_break_speed: reader.read_double("railing_break_speed")?,
            vault_damage: reader.read_double("vault_damage")?,
            crate_damage: reader.read_double("crate_damage")?,
            crate_draft: reader.read_double("crate_draft")?,
            crate_lift_depth: reader.read_double("crate_lift_depth")?,
            crate_float_drag: reader.read_double("crate_float_drag")?,
            crate_float_pull: reader.read_double("crate_float_pull")?,
            crate_adrift_depth: reader.read_double("crate_adrift_depth")?,
            crate_aground_slack: reader.read_double("crate_aground_slack")?,
            struck_knockback: reader.read_double("struck_knockback")?,
            struck_stagger: reader.read_double("struck_stagger")?,
            ..BrawlRules::default()
        };
        if reader.has("burst_reach") {
            made.burst_reach = reader.read_double("burst_reach")?;
            made.burst_speed = reader.read_double("burst_speed")?;
            made.burst_full_head = reader.read_double("burst_full_head")?;
            made.burst_stagger = reader.read_double("burst_stagger")?;
        }

        reader.end()?;
        Ok(made)
    }

    pub fn read_bonus_kind(value: &JsonValue, where_: &str) -> Result<BonusKind, DataError> {
        let mut reader = DataReader::new(value, "BonusKind", where_)?;
        let mut made = BonusKind {
            title: reader.read_string("title")?,
            radius: reader.read_double("radius")?,
            height: reader.read_double("height")?,
            mark: reader.read_color("mark")?,
            icon: reader.read_string("icon")?,
            spare_meter: reader.read_bool("spare_meter")?,
            jump_height: reader.read_double("jump_height")?,
            grip_angle_deg: reader.read_double("grip_angle_deg")?,
            stand_limit_deg: reader.read_double("stand_limit_deg")?,
            knockback_share: reader.read_double("knockback_share")?,
            climb_reach: reader.read_double("climb_reach")?,
            ladder_speed_mult: reader.read_double("ladder_speed_mult")?,
            pace_mult: reader.read_double("pace_mult")?,
            tackle_share: reader.read_double("tackle_share")?,
            tackle_from: reader.read_double("tackle_from")?,
            kick_mult: reader.read_double("kick_mult")?,
            undertow_reach: reader.read_double("undertow_reach")?,
            swim_pace_mult: reader.read_double("swim_pace_mult")?,
            shove_mult: reader.read_double("shove_mult")?,
            shove_stagger: reader.read_double("shove_stagger")?,
            knocks_loose: reader.read_int("knocks_loose")?,
            loose_share: reader.read_double("loose_share")?,
            finds: reader.read_int("finds")?,
            ..BonusKind::default()
        };
        if reader.has("stamina_mult") {
            made.stamina_mult = reader.read_double("stamina_mult")?;
        }

        reader.end()?;
        Ok(made)
    }

    /// Inline, or a file of its own that it then goes by (BonusKind.ResourcePath).
    pub fn read_bonus_kind_of(
        value: &JsonValue,
        where_: &str,
        files: Option<&DataFiles>,
    ) -> Result<BonusKind, DataError> {
        let mut made = DataFiles::read(value, where_, files, Self::read_bonus_kind)?;
        made.resource_path = DataFiles::external_path(value)
            .unwrap_or_default()
            .to_string();
        Ok(made)
    }

    /// A kind two rules name by its file is a separate kind to each, as in the Godot game.
    pub fn read_bonus_rules(
        value: &JsonValue,
        where_: &str,
        files: Option<&DataFiles>,
    ) -> Result<BonusRules, DataError> {
        let mut reader = DataReader::new(value, "BonusRules", where_)?;
        let mut made = BonusRules {
            kinds: reader.read_list("kinds", |item, at| {
                Self::read_bonus_kind_of(item, at, files).map(Arc::new)
            })?,
            ..BonusRules::default()
        };
        made.odds = reader.read_double_array("odds")?;
        made.first = reader.read_double("first")?;
        made.interval = reader.read_double("interval")?;
        made.jitter = reader.read_double("jitter")?;
        made.deck_spots = reader.read_bool("deck_spots")?;
        if reader.has("below_per_seat") {
            made.below_per_seat = reader.read_double("below_per_seat")?;
            made.below_odds = reader.read_double_array("below_odds")?;
            made.below_dry = reader.read_double("below_dry")?;
        }

        made.knocked_loose = reader.read_int("knocked_loose")?;
        made.knock_flight = reader.read_double("knock_flight")?;
        made.loose_settle = reader.read_double("loose_settle")?;
        made.loser_waits = reader.read_double("loser_waits")?;
        made.knocker_waits = reader.read_double("knocker_waits")?;
        made.drop_on_out = reader.read_bool("drop_on_out")?;
        made.spill_funnel = reader.read_double("spill_funnel")?;
        made.spill_parted = reader.read_double("spill_parted")?;
        made.spill_pour = reader.read_double("spill_pour")?;
        made.spill_gave_way = reader.read_double("spill_gave_way")?;
        made.spill_cargo = reader.read_double("spill_cargo")?;
        made.spill_most = reader.read_int("spill_most")?;
        made.spill_spread = reader.read_double("spill_spread")?;
        made.spill_lift = reader.read_double("spill_lift")?;
        made.parted_from = reader.read_double("parted_from")?;
        made.spill_along_near = reader.read_double("spill_along_near")?;
        made.spill_along_far = reader.read_double("spill_along_far")?;
        made.deck_clear = reader.read_double("deck_clear")?;
        made.aground_depth = reader.read_double("aground_depth")?;
        made.fall_lift = reader.read_double("fall_lift")?;
        made.finder_seat_range = reader.read_double("finder_seat_range")?;
        made.sea_from = reader.read_double("sea_from")?;
        made.sea_least = reader.read_int("sea_least")?;
        made.sea_off = reader.read_double("sea_off")?;
        made.sea_drift = reader.read_double("sea_drift")?;
        made.adrift_at = reader.read_double("adrift_at")?;
        reader.end()?;
        Ok(made)
    }

    /// A ship read from a file goes by that file's name.
    pub fn read_match_rules(
        value: &JsonValue,
        where_: &str,
        data_root: &str,
    ) -> Result<MatchRules, DataError> {
        let files = DataFiles::new(data_root);
        let mut reader = DataReader::new(value, "MatchRules", where_)?;
        let mut made = MatchRules {
            data_root: data_root.to_string(),
            ..MatchRules::default()
        };
        made.seats = reader.read_int("seats")?;
        made.humans = reader.read_int("humans")?;
        made.bot_tier = reader.read_string("bot_tier")?;
        made.countdown = reader.read_double("countdown")?;
        if let Some(rules) = reader.read_object("rules")? {
            made.rules = Some(Arc::new(DataFiles::read(
                rules,
                &reader.at("rules"),
                Some(&files),
                Self::read_brawl_rules,
            )?));
        }

        if let Some(ship) = reader.read_object("ship")? {
            let kinds = Arc::new(PropKinds::load(data_root)?);
            let mut layout =
                DataFiles::read(ship, &reader.at("ship"), Some(&files), |item, at| {
                    ShipLoaders::read_ship_layout(item, at, Some(&kinds))
                })?;
            if let Some(file) = DataFiles::external_path(ship) {
                layout.resource_name = Path::new(file)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default();
            }
            layout.loosen(&kinds);

            made.ship = Some(Arc::new(layout));
        }

        if let Some(sinking) = reader.read_object("sinking")? {
            made.sinking = Some(Arc::new(DataFiles::read(
                sinking,
                &reader.at("sinking"),
                Some(&files),
                |item, at| SinkingLoaders::read_sink_scenario(item, at, Some(&files)),
            )?));
        }

        made.fast_clock = reader.read_double("fast_clock")?;
        if let Some(bonus_rules) = reader.read_object("bonus_rules")? {
            made.bonus_rules = Some(Arc::new(DataFiles::read(
                bonus_rules,
                &reader.at("bonus_rules"),
                Some(&files),
                |item, at| Self::read_bonus_rules(item, at, Some(&files)),
            )?));
        }

        reader.end()?;
        Ok(made)
    }

    pub fn read_index_rules(value: &JsonValue, where_: &str) -> Result<IndexRules, DataError> {
        let mut reader = DataReader::new(value, "IndexRules", where_)?;
        let made = IndexRules {
            surface_cell: reader.read_double("surface_cell")?,
            surface_band: reader.read_double("surface_band")?,
            scan_over: reader.read_double("scan_over")?,
            body_cell: reader.read_double("body_cell")?,
        };
        reader.end()?;
        Ok(made)
    }

    pub fn read_replay_rules(value: &JsonValue, where_: &str) -> Result<ReplayRules, DataError> {
        let mut reader = DataReader::new(value, "ReplayRules", where_)?;
        let made = ReplayRules {
            keep_newest: reader.read_int("keep_newest")?,
        };
        reader.end()?;
        Ok(made)
    }
}
