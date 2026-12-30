//! A bot's difficulty and nothing else; the numbers live in Data/bots/*.json, one per tier.

use crate::bonus_kind::BonusKind;
use crate::data::bot_loaders::BotLoaders;
use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::prop_kinds::json_names;
use crate::sim_math::SimMath;
use std::path::Path;
use std::sync::Arc;

/// The knobs `get` and `set` reach by name (C#'s two switches), each a field of the same name.
macro_rules! knob_fields {
    ($($name:literal => $field:ident),* $(,)?) => {
        fn knob(&self, field: &str) -> Option<f64> {
            match field {
                $($name => Some(self.$field),)*
                _ => None,
            }
        }

        fn knob_mut(&mut self, field: &str) -> Option<&mut f64> {
            match field {
                $($name => Some(&mut self.$field),)*
                _ => None,
            }
        }
    };
}

#[derive(Clone, Debug)]
pub struct BotProfile {
    /// Easiest first: the order the menu lists the tiers in.
    pub difficulty: i32,
    /// How many ticks old the snapshot a bot acts on is.
    pub reaction_ticks: i32,
    /// Ticks between thinks: re-scoring its intents and re-choosing its target.
    pub think_period: i32,
    /// Past this many walk-graph zones, think every big_ship_think_period (ForShip); 0: never.
    pub big_ship_zones: i32,
    pub big_ship_think_period: i32,
    /// Each heading is off by up to this either way.
    pub aim_error_deg: f64,
    /// So that none turns faster than a person.
    pub turn_rate_deg: f64,
    /// Chance per think to brace against a facing windup.
    pub brace_read: f64,
    /// Chance per think to answer a bracing target with a charge.
    pub charge_read: f64,
    /// Score for getting the target between itself and the water before it shoves.
    pub lineup_weight: f64,
    /// The plain approach's score: LineupWeight times the drop's nearness must clear it.
    pub hunt_weight: f64,
    /// Making for high ground with nobody to go at: anything beats it, it beats standing still.
    pub wander_weight: f64,
    /// Kept from the waterline and the deck's open edges.
    pub edge_margin_m: f64,
    /// Late, times her deck share under: hunt and line-up gain, edge margin given up.
    pub late_hunt_gain: f64,
    pub late_margin_share: f64,
    /// While she is level no shove sends a seat within this of water, a drop or a railing.
    pub spar_margin_m: f64,
    pub spar_until: f64,
    /// Sparring, a shove held at one seat this long: let it be spar_release_s, go at another.
    pub spar_patience_s: f64,
    pub spar_release_s: f64,
    /// Highest over nearest, 0…1.
    pub king_of_hill_bias: f64,
    /// Less KingOfHillBias once crowd_seats stand on the highest ground: a crowd, not a prize.
    pub crowd_taper: f64,
    pub crowd_seats: i32,
    /// How far over a shove would put the target, 0…1; braced_exposure's share if it braces.
    pub exposure_weight: f64,
    pub braced_exposure: f64,
    /// Less a target that another seat stands nearer than the bot, 0…1.
    pub crowd_aversion: f64,
    /// Holds its shove while another seat could land one on it: a shove leaves its back open.
    pub minds_its_back: bool,
    /// Shoves at where a body will be as the shove lands: this share of its way there.
    pub shove_lead: f64,
    /// Chance per think to see what throws a body over: straight, aside or charged (BotThrows).
    pub throw_read: f64,
    /// Chance per think to step off the line of a seat within back_reach_m that could throw it.
    pub back_read: f64,
    pub back_reach_m: f64,
    /// Chance per think to charge at a seat out of reach, within ambush_m, that it would throw.
    pub ambush_read: f64,
    pub ambush_m: f64,
    /// Held this long at most for somebody to come in reach.
    pub ambush_s: f64,
    /// Its way bends this much off edges it could be shoved over, a seat within inboard_from_m.
    pub inboard_weight: f64,
    pub inboard_from_m: f64,
    /// The shove it keeps off edges for: 0 a quick one, 1 a charged one.
    pub throw_fear: f64,
    /// Chance per think to shove a charging seat before it lets go, where a brace would break.
    pub charge_answer: f64,
    /// Braced this long at a seat that throws nothing, it lets go for brace_rest_s; 0: never.
    pub brace_most_s: f64,
    pub brace_rest_s: f64,
    /// More to a target that shoved it this lately, and it goes at that one off its perch too.
    pub grudge_weight: f64,
    pub grudge_s: f64,
    /// On its way with nobody in mind, it faces a seat this near rather than its way.
    pub watch_near_m: f64,
    /// How far a seat's temper leans it from its tier, 0…1 (BotTemper).
    pub temper_spread: f64,
    /// To anyone, off its perch too; from here to roam_m a temper alone sets them, no tier's file.
    pub brawl_draw: f64,
    /// As much again for each bonus the target is seen to hold.
    pub prize_draw: f64,
    /// With nobody else near the target.
    pub lone_draw: f64,
    /// Staggered, off its breath, or at blows with another.
    pub weak_draw: f64,
    /// On its ground it keeps this far from everyone.
    pub keep_off_m: f64,
    /// Metres of height it gives up for each other seat on a perch: 3 is about a deck.
    pub perch_share_m: f64,
    /// Over 0, its perch is the lowest open deck clear of the water, where swimmers climb out.
    pub waterside: f64,
    /// Less a bonus that another seat is nearer to, 0…1.
    pub bonus_yield: f64,
    /// Score for walking her rooms and decks, to places roam_m off at most (BotRoam).
    pub roam_weight: f64,
    pub roam_m: f64,
    /// No headway to a stair across open deck this long: it goes round through the rooms.
    pub detour_after_s: f64,
    /// Stairs no wider walked by their middle (BotStair), not by margins; 0 for none.
    pub narrow_stair_m: f64,
    /// Lapses per second, each mistake_seconds; heedless_lapses of them ignore open drops.
    pub mistake_rate: f64,
    pub mistake_seconds: f64,
    pub heedless_lapses: f64,
    /// It climbs out for its refuge once its floor is under this above the sea.
    pub climb_margin_m: f64,
    /// Past refuge_from, also once a lower portal on its way there is under this.
    pub refuge_margin_m: f64,
    /// Past refuge_from, refuge marked down refuge_rise_s of the water's rise seen over this.
    pub refuge_window_s: f64,
    pub refuge_rise_s: f64,
    /// Kept unless another stands this much higher, so a small heel does not swap it.
    pub refuge_keep_m: f64,
    pub refuge_from: f64,
    /// Both on its perch: lead the target by this share of its travel over the reaction time.
    pub perch_lead: f64,
    /// Going at a target off its perch (anyone, before refuge_from) scores this share, 0…1.
    pub survival_hunt_scale: f64,
    /// A seat in the sea this near is its target: it guards the edge against its climbing out.
    pub guard_range_m: f64,
    /// Told of a lurch, within this of the side going down, or a drop that way, it walks off.
    pub ride_margin_m: f64,
    pub dodges_cargo: bool,
    /// Past this share under, empty hands go for a lifebuoy in buoy_range_m (buoy_weight).
    pub buoy_from: f64,
    pub buoy_weight: f64,
    pub buoy_range_m: f64,
    /// Charges a seat holding a lifebuoy.
    pub steals: bool,
    /// Times a better bonus's gain, less up to bonus_walk_share the farther it lies.
    pub bonus_weight: f64,
    pub bonus_range_m: f64,
    pub bonus_range_hull_m: f64,
    pub bonus_walk_share: f64,
    /// Its floor and way must stand this above the water (at least climb_margin_m).
    pub bonus_margin_m: f64,
    /// Swims for a bonus afloat this near that its cold lasts twice over (ADR 0105).
    pub bonus_swim_m: f64,
    /// Each Finder held widens its bonus range and swim by this share (ADR 0111).
    pub finder_range_share: f64,
    /// Its range is this share wider for a bonus lying below from the start (ADR 0610).
    pub below_range_share: f64,
    /// No nearer by its way this long: it lets that bonus be for bonus_forsake_s (ADR 0113).
    pub bonus_give_up_s: f64,
    pub bonus_forsake_s: f64,
    /// Nearer by this counts as getting nearer; one within bonus_by_it_m is let be too.
    pub bonus_nearer_m: f64,
    pub bonus_by_it_m: f64,
    /// Share of a walk that must run uphill for it to climb, else across the slope (ADR 0106).
    pub climb_across: f64,
    /// In the file's order (Godot's Dictionary, read through WorthOf); kinds left out: never.
    pub bonus_worth: Vec<(Arc<BonusKind>, f64)>,
    /// How much better another intent or target must score to switch: no dithering.
    pub hysteresis: f64,
    /// Sees through no wall, deck or hull; hears within hearing_m through anything.
    pub eye_height_m: f64,
    pub hearing_m: f64,
    pub memory_seconds: f64,
    /// How far it sees in an unlit cell.
    pub dark_sight_m: f64,
}

impl Default for BotProfile {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        BotProfile {
            difficulty: 0,
            reaction_ticks: 0,
            think_period: 0,
            big_ship_zones: 0,
            big_ship_think_period: 0,
            aim_error_deg: 0.0,
            turn_rate_deg: 0.0,
            brace_read: 0.0,
            charge_read: 0.0,
            lineup_weight: 0.0,
            hunt_weight: 0.0,
            wander_weight: 0.0,
            edge_margin_m: 0.0,
            late_hunt_gain: 0.0,
            late_margin_share: 0.0,
            spar_margin_m: 0.0,
            spar_until: 0.0,
            spar_patience_s: 0.0,
            spar_release_s: 0.0,
            king_of_hill_bias: 0.0,
            crowd_taper: 0.0,
            crowd_seats: 0,
            exposure_weight: 0.0,
            braced_exposure: 0.0,
            crowd_aversion: 0.0,
            minds_its_back: false,
            shove_lead: 0.0,
            throw_read: 0.0,
            back_read: 0.0,
            back_reach_m: 0.0,
            ambush_read: 0.0,
            ambush_m: 0.0,
            ambush_s: 0.0,
            inboard_weight: 0.0,
            inboard_from_m: 0.0,
            throw_fear: 0.0,
            charge_answer: 0.0,
            brace_most_s: 0.0,
            brace_rest_s: 0.0,
            grudge_weight: 0.0,
            grudge_s: 0.0,
            watch_near_m: 0.0,
            temper_spread: 0.0,
            brawl_draw: 0.0,
            prize_draw: 0.0,
            lone_draw: 0.0,
            weak_draw: 0.0,
            keep_off_m: 0.0,
            perch_share_m: 0.0,
            waterside: 0.0,
            bonus_yield: 0.0,
            roam_weight: 0.0,
            roam_m: 0.0,
            detour_after_s: 0.0,
            narrow_stair_m: 0.0,
            mistake_rate: 0.0,
            mistake_seconds: 0.0,
            heedless_lapses: 0.0,
            climb_margin_m: 0.0,
            refuge_margin_m: 0.0,
            refuge_window_s: 0.0,
            refuge_rise_s: 0.0,
            refuge_keep_m: 0.0,
            refuge_from: 0.0,
            perch_lead: 0.0,
            survival_hunt_scale: 0.0,
            guard_range_m: 0.0,
            ride_margin_m: 0.0,
            dodges_cargo: false,
            buoy_from: 0.0,
            buoy_weight: 0.0,
            buoy_range_m: 0.0,
            steals: false,
            bonus_weight: 0.0,
            bonus_range_m: 0.0,
            bonus_range_hull_m: 0.0,
            bonus_walk_share: 0.0,
            bonus_margin_m: 0.0,
            bonus_swim_m: 0.0,
            finder_range_share: 0.0,
            below_range_share: 0.0,
            bonus_give_up_s: 0.0,
            bonus_forsake_s: 0.0,
            bonus_nearer_m: 0.25,
            bonus_by_it_m: 2.0,
            climb_across: 0.3,
            bonus_worth: Default::default(),
            hysteresis: 0.0,
            eye_height_m: 0.0,
            hearing_m: 0.0,
            memory_seconds: 0.0,
            dark_sight_m: 0.0,
        }
    }
}

impl BotProfile {
    pub const DIRECTORY: &str = "bots";

    /// What Problems() checks: these within 0…1, NON_NEGATIVE's not below 0.
    pub const SHARES: &'static [&str] = &[
        "brace_read",
        "charge_read",
        "shove_lead",
        "throw_read",
        "back_read",
        "ambush_read",
        "throw_fear",
        "charge_answer",
        "grudge_weight",
        "temper_spread",
        "lineup_weight",
        "hunt_weight",
        "wander_weight",
        "king_of_hill_bias",
        "heedless_lapses",
        "crowd_taper",
        "exposure_weight",
        "braced_exposure",
        "crowd_aversion",
        "late_margin_share",
        "spar_until",
        "refuge_from",
        "perch_lead",
        "survival_hunt_scale",
        "buoy_from",
        "bonus_walk_share",
        "climb_across",
        "waterside",
        "bonus_yield",
        "roam_weight",
    ];

    pub const NON_NEGATIVE: &'static [&str] = &[
        "aim_error_deg",
        "back_reach_m",
        "ambush_m",
        "ambush_s",
        "brace_most_s",
        "brace_rest_s",
        "inboard_weight",
        "inboard_from_m",
        "grudge_s",
        "watch_near_m",
        "brawl_draw",
        "prize_draw",
        "lone_draw",
        "weak_draw",
        "keep_off_m",
        "perch_share_m",
        "roam_m",
        "edge_margin_m",
        "late_hunt_gain",
        "spar_margin_m",
        "spar_patience_s",
        "spar_release_s",
        "mistake_rate",
        "mistake_seconds",
        "climb_margin_m",
        "refuge_window_s",
        "refuge_rise_s",
        "refuge_keep_m",
        "refuge_margin_m",
        "guard_range_m",
        "ride_margin_m",
        "detour_after_s",
        "narrow_stair_m",
        "hysteresis",
        "eye_height_m",
        "hearing_m",
        "memory_seconds",
        "dark_sight_m",
        "buoy_weight",
        "buoy_range_m",
        "bonus_weight",
        "bonus_swim_m",
        "finder_range_share",
        "below_range_share",
        "bonus_give_up_s",
        "bonus_forsake_s",
        "bonus_nearer_m",
        "bonus_by_it_m",
    ];

    /// From spar_margin_m all dry to none once spar_until is under (ADR 0056).
    pub fn spar_margin(&self, under: f64) -> f64 {
        if under >= self.spar_until {
            return 0.0;
        }

        self.spar_margin_m * (1.0 - (under / self.spar_until))
    }

    /// `bots/TIER.json` under the Data folder; `None` where there is no such file.
    pub fn for_tier(data_root: &str, tier: &str) -> Result<Option<BotProfile>, DataError> {
        let relative = format!("{}/{tier}.json", Self::DIRECTORY);
        if !shoal_os::is_file(Path::new(data_root).join(&relative)) {
            return Ok(None);
        }

        let files = DataFiles::new(data_root);
        let value = files.file(&relative)?;
        BotLoaders::read_bot_profile(&value, &relative, Some(&files)).map(Some)
    }

    /// Easiest first, ties by name: the folder's own order is the machine's.
    pub fn tiers(data_root: &str) -> Result<Vec<String>, DataError> {
        let mut found = Vec::new();
        for name in json_names(&Path::new(data_root).join(Self::DIRECTORY)) {
            let profile = Self::for_tier(data_root, &name)?
                .expect("a tier listed from the folder has its file");
            found.push((profile.difficulty, name));
        }

        found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        Ok(found.into_iter().map(|(_, name)| name).collect())
    }

    pub fn copy(&self) -> Arc<BotProfile> {
        Arc::new(self.clone())
    }

    pub fn for_ship(self: &Arc<Self>, zones: i32) -> Arc<BotProfile> {
        if self.big_ship_zones <= 0 || zones <= self.big_ship_zones {
            return Arc::clone(self);
        }

        let mut big = (**self).clone();
        big.think_period = self.big_ship_think_period;
        Arc::new(big)
    }

    /// In proportion past bonus_range_hull_m (the steamer's, where the ranges were weighed).
    pub fn bonus_range(&self, hull_length: f64) -> f64 {
        self.bonus_range_m * SimMath::max(1.0, hull_length / self.bonus_range_hull_m)
    }

    pub fn finding(&self, finds: i32) -> f64 {
        1.0 + (self.finder_range_share * finds as f64)
    }

    /// A kind read from the same file is the same kind, as the Godot game keeps a file once.
    pub fn worth_of(&self, kind: &Arc<BonusKind>) -> f64 {
        for (worth, value) in &self.bonus_worth {
            if Arc::ptr_eq(worth, kind) {
                return *value;
            }
        }

        if !kind.resource_path.is_empty() {
            for (worth, value) in &self.bonus_worth {
                if worth.resource_path == kind.resource_path {
                    return *value;
                }
            }
        }

        0.0
    }

    /// As the Godot game's get().
    pub fn get(&self, field: &str) -> f64 {
        match self.knob(field) {
            Some(value) => value,
            None => panic!("{field} is no knob of a bot's"),
        }
    }

    /// As the Godot game's set().
    pub fn set(&mut self, field: &str, value: f64) {
        match self.knob_mut(field) {
            Some(knob) => *knob = value,
            None => panic!("{field} is no knob of a bot's"),
        }
    }

    /// Empty when it can play; Get refuses a name it does not know, where Godot says no knob.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.reaction_ticks < 0 {
            found.push("bot: reaction_ticks must not be negative".to_string());
        }

        if self.think_period < 1 {
            found.push("bot: think_period must be at least 1".to_string());
        }

        if self.big_ship_zones < 0 {
            found.push("bot: big_ship_zones must not be negative".to_string());
        }

        if self.big_ship_zones > 0 && self.big_ship_think_period < 1 {
            found.push("bot: big_ship_think_period must be at least 1".to_string());
        }

        if self.turn_rate_deg <= 0.0 {
            found.push("bot: turn_rate_deg must be positive".to_string());
        }

        if self.crowd_seats < 1 {
            found.push("bot: crowd_seats must be at least 1".to_string());
        }

        if self.bonus_range_m <= 0.0 {
            found.push("bot: bonus_range_m must be positive".to_string());
        }

        if self.bonus_range_hull_m <= 0.0 {
            found.push("bot: bonus_range_hull_m must be positive".to_string());
        }

        if self.bonus_margin_m < self.climb_margin_m {
            found.push("bot: bonus_margin_m must be at least climb_margin_m".to_string());
        }

        // A loader refuses a kind there is not (null in C#), so only a negative worth is left.
        if self.bonus_worth.iter().any(|(_, worth)| *worth < 0.0) {
            found.push("bot: bonus_worth must be of kinds there are, none negative".to_string());
        }

        for &field in Self::SHARES.iter().chain(Self::NON_NEGATIVE) {
            let share = Self::SHARES.contains(&field);
            let value = self.get(field);
            if value < 0.0 {
                let must = if share {
                    "be within 0…1"
                } else {
                    "not be negative"
                };
                found.push(format!("bot: {field} must {must}"));
            } else if share && value > 1.0 {
                found.push(format!("bot: {field} must be within 0…1"));
            }
        }

        found
    }

    knob_fields! {
        "brace_read" => brace_read,
        "charge_read" => charge_read,
        "shove_lead" => shove_lead,
        "throw_read" => throw_read,
        "back_read" => back_read,
        "back_reach_m" => back_reach_m,
        "ambush_read" => ambush_read,
        "ambush_m" => ambush_m,
        "ambush_s" => ambush_s,
        "inboard_weight" => inboard_weight,
        "inboard_from_m" => inboard_from_m,
        "throw_fear" => throw_fear,
        "charge_answer" => charge_answer,
        "brace_most_s" => brace_most_s,
        "brace_rest_s" => brace_rest_s,
        "grudge_weight" => grudge_weight,
        "grudge_s" => grudge_s,
        "watch_near_m" => watch_near_m,
        "temper_spread" => temper_spread,
        "brawl_draw" => brawl_draw,
        "prize_draw" => prize_draw,
        "lone_draw" => lone_draw,
        "weak_draw" => weak_draw,
        "keep_off_m" => keep_off_m,
        "perch_share_m" => perch_share_m,
        "waterside" => waterside,
        "bonus_yield" => bonus_yield,
        "roam_weight" => roam_weight,
        "roam_m" => roam_m,
        "lineup_weight" => lineup_weight,
        "hunt_weight" => hunt_weight,
        "wander_weight" => wander_weight,
        "king_of_hill_bias" => king_of_hill_bias,
        "heedless_lapses" => heedless_lapses,
        "crowd_taper" => crowd_taper,
        "exposure_weight" => exposure_weight,
        "braced_exposure" => braced_exposure,
        "crowd_aversion" => crowd_aversion,
        "late_margin_share" => late_margin_share,
        "spar_until" => spar_until,
        "refuge_from" => refuge_from,
        "perch_lead" => perch_lead,
        "survival_hunt_scale" => survival_hunt_scale,
        "buoy_from" => buoy_from,
        "bonus_walk_share" => bonus_walk_share,
        "aim_error_deg" => aim_error_deg,
        "edge_margin_m" => edge_margin_m,
        "late_hunt_gain" => late_hunt_gain,
        "spar_margin_m" => spar_margin_m,
        "spar_patience_s" => spar_patience_s,
        "spar_release_s" => spar_release_s,
        "mistake_rate" => mistake_rate,
        "mistake_seconds" => mistake_seconds,
        "climb_margin_m" => climb_margin_m,
        "refuge_window_s" => refuge_window_s,
        "refuge_rise_s" => refuge_rise_s,
        "refuge_keep_m" => refuge_keep_m,
        "refuge_margin_m" => refuge_margin_m,
        "guard_range_m" => guard_range_m,
        "ride_margin_m" => ride_margin_m,
        "detour_after_s" => detour_after_s,
        "narrow_stair_m" => narrow_stair_m,
        "hysteresis" => hysteresis,
        "eye_height_m" => eye_height_m,
        "hearing_m" => hearing_m,
        "memory_seconds" => memory_seconds,
        "dark_sight_m" => dark_sight_m,
        "buoy_weight" => buoy_weight,
        "buoy_range_m" => buoy_range_m,
        "bonus_weight" => bonus_weight,
        "bonus_range_m" => bonus_range_m,
        "bonus_margin_m" => bonus_margin_m,
        "bonus_swim_m" => bonus_swim_m,
        "finder_range_share" => finder_range_share,
        "below_range_share" => below_range_share,
        "bonus_give_up_s" => bonus_give_up_s,
        "bonus_forsake_s" => bonus_forsake_s,
        "bonus_nearer_m" => bonus_nearer_m,
        "bonus_by_it_m" => bonus_by_it_m,
        "climb_across" => climb_across
    }
}
