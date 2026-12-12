//! A bot's difficulty and nothing else: its knobs, the weights its intents are scored by, and what
//! it perceives. The numbers live in Data/bots/*.json, one file per tier.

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

/// A bot's difficulty — this and nothing else: its knobs, the weights its intents are scored by, and what it perceives. The numbers live in Data/bots/*.json, one file per tier.
#[derive(Clone, Debug)]
pub struct BotProfile {
    /// Where the tier stands among the others, easiest first: the order the menu lists them in.
    pub difficulty: i32,
    /// How many ticks old the snapshot a bot acts on is.
    pub reaction_ticks: i32,
    /// Ticks between thinks: re-scoring its intents and re-choosing its target.
    pub think_period: i32,
    /// On a ship whose decks' walk graph has more than BigShipZones zones, the ticks between thinks instead (ForShip): a think there costs many times what it does on a small ship. 0 zones for none.
    pub big_ship_zones: i32,
    pub big_ship_think_period: i32,
    /// Each choice of heading is off by up to this many degrees either way.
    pub aim_error_deg: f64,
    /// The fastest a bot turns its look, so that none turns faster than a person.
    pub turn_rate_deg: f64,
    /// The chance, rolled each think, that a bot braces against a facing windup.
    pub brace_read: f64,
    /// The chance, rolled each think, that a bot answers a bracing target with a charge.
    pub charge_read: f64,
    /// How much a bot wants its target between itself and the water before it shoves: the line-up intent's score, against the plain approach's.
    pub lineup_weight: f64,
    /// The plain approach's score: the bar LineupWeight, times how near its drop the target stands, must clear for the bot to come round it first.
    pub hunt_weight: f64,
    /// The score of making for high ground with nobody to go at: anything beats it, and it beats standing still.
    pub wander_weight: f64,
    /// How far a bot keeps from the waterline and the deck's open edges, in metres.
    pub edge_margin_m: f64,
    /// Late in the sinking a bot presses. Times the share of her deck area under water: how much more the hunt and the line-up score, and the share of its edge margin it gives up — the last perches are fought for at their edges, not shared.
    pub late_hunt_gain: f64,
    pub late_margin_share: f64,
    /// While the ship is level a bot spars: no charge, no shove or line-up sending a seat at water,
    /// an open drop or a railing within SparMargin(). The margin fades as her deck area goes under
    /// and is gone at spar_until of it.
    pub spar_margin_m: f64,
    pub spar_until: f64,
    /// Sparring, a bot that has held its shove at one seat this many seconds running — a shove that would send it at a railing, say, backed into a corner — lets that seat be for SparReleaseS and goes at another: it neither stands over it nor lets it go.
    pub spar_patience_s: f64,
    pub spar_release_s: f64,
    /// How much a bot would rather go at whoever stands highest than at whoever stands nearest, 0…1.
    pub king_of_hill_bias: f64,
    /// How much less KingOfHillBias counts once CrowdSeats or more stand on the highest ground the bot can reach, 0…1: up there is a crowd, not a prize.
    pub crowd_taper: f64,
    pub crowd_seats: i32,
    /// How much a target counts for how far over a shove would put it — the water or an open drop close behind it — 0…1, and the share of that which counts while it braces.
    pub exposure_weight: f64,
    pub braced_exposure: f64,
    /// How much less a target counts that another seat stands nearer than the bot, 0…1.
    pub crowd_aversion: f64,
    /// Whether a bot holds its shove while a seat other than its victim could land one on it: a shove thrown then leaves its back open.
    pub minds_its_back: bool,
    /// How long, in seconds, a bot making for a stair across an open deck goes without headway before it goes round through the rooms beside the deck.
    pub detour_after_s: f64,
    /// Up or down a stair no wider than this, in metres, along its route, a bot walks the stair's middle and keeps off its open sides by that alone (BotStair): the easy tier's wide edge margin and late reckoning would walk it off a ladder's side. 0 for none.
    pub narrow_stair_m: f64,
    /// How often, per second, a bot lapses: for MistakeSeconds it walks a heading of its own stream's choosing, still keeping off the water — and off open drops too, but for the share HeedlessLapses of its lapses, which may take it off an unrailed edge or through a gap in a railing.
    pub mistake_rate: f64,
    pub mistake_seconds: f64,
    pub heedless_lapses: f64,
    /// It climbs out for its refuge once its floor is under this many metres above the sea, or,
    /// past refuge_from, once a portal on its way there lower than its feet is under
    /// refuge_margin_m.
    pub climb_margin_m: f64,
    pub refuge_margin_m: f64,
    /// Its refuge is the highest ground it can reach; past refuge_from, marked down refuge_rise_s
    /// seconds of the water's rise seen over refuge_window_s. Kept through a lurch, and else unless
    /// another stands refuge_keep_m higher, so a small heel swinging across does not swap it.
    pub refuge_window_s: f64,
    pub refuge_rise_s: f64,
    pub refuge_keep_m: f64,
    pub refuge_from: f64,
    /// Once it and its target stand on its perch — its refuge or the highest ground — how far ahead of the target a bot aims, 0…1: this share of where the target's seen velocity carries it over the bot's reaction time. The last perch is fought for, not circled round.
    pub perch_lead: f64,
    /// A bot fights over the spot it stands on, once it sees RefugeFrom of the ship under water: going at a target neither in its refuge nor on its highest ground — or at anyone before then — scores this share of what it would, 0…1 — 0 leaves it be.
    pub survival_hunt_scale: f64,
    /// How near, in metres, a seat in the sea must be for the bot to make it its target and guard the edge against its climbing out.
    pub guard_range_m: f64,
    /// Told of a lurch, a bot within this many metres of the side it will put down, or of an unrailed drop that way, walks away from it; any farther, it stays.
    pub ride_margin_m: f64,
    /// Whether a bot steps out of the path of a crate it sees sliding at it: the easy tier is caught by the cargo.
    pub dodges_cargo: bool,
    /// Once buoy_from of her deck area is under, a bot with empty hands goes for the nearest
    /// lifebuoy within buoy_range_m, scored buoy_weight by that share; one that steals charges a
    /// seat holding one.
    pub buoy_from: f64,
    pub buoy_weight: f64,
    pub buoy_range_m: f64,
    pub steals: bool,
    /// A bonus worth more than its own, in range, scores bonus_weight times the gain, less up to
    /// bonus_walk_share the farther it lies, while its floor and way stand bonus_margin_m above the
    /// water (never below climb_margin_m). Kinds bonus_worth leaves out are never gone for.
    pub bonus_weight: f64,
    pub bonus_range_m: f64,
    pub bonus_range_hull_m: f64,
    pub bonus_walk_share: f64,
    pub bonus_margin_m: f64,
    /// In the sea, a bot swims for a bonus afloat within bonus_swim_m that its cold lasts for
    /// twice over, before it makes for a way out (ADR 0105).
    pub bonus_swim_m: f64,
    /// Each Finder it holds (BonusKind.finds) widens its bonus range and its swim for one afloat
    /// by this share of theirs (ADR 0111).
    pub finder_range_share: f64,
    /// A bonus it has gone for bonus_give_up_s without getting nearer by its way there — held
    /// back, shoved off it, no way round — it lets be for bonus_forsake_s (ADR 0113).
    pub bonus_give_up_s: f64,
    pub bonus_forsake_s: f64,
    /// How much nearer by its way, in metres, a bonus must come for it to be getting nearer; and
    /// how near the one it lets be another must lie for it to let that be too.
    pub bonus_nearer_m: f64,
    pub bonus_by_it_m: f64,
    /// How much of a unit walk or hold must run uphill for it to climb (ADR 0106), 0…1: under it,
    /// it runs across the slope.
    pub climb_across: f64,
    /// What a bonus of each kind is worth, kind by kind in the file's order: the Godot game's Dictionary of kinds, read through WorthOf.
    pub bonus_worth: Vec<(Arc<BonusKind>, f64)>,
    /// How much better another intent or target must score than the bot's current one before it switches: what keeps it from dithering between two.
    pub hysteresis: f64,
    /// It sees a body with no wall, deck or hull between their eyes, hears one within hearing_m
    /// through anything, and remembers it memory_seconds; in an unlit cell it sees no farther than
    /// dark_sight_m.
    pub eye_height_m: f64,
    pub hearing_m: f64,
    pub memory_seconds: f64,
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

    /// The knobs that are shares, 0…1, and those that must not be negative: what Problems() checks, each the name of one of the knobs below.
    pub const SHARES: &'static [&str] = &[
        "brace_read",
        "charge_read",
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
    ];

    pub const NON_NEGATIVE: &'static [&str] = &[
        "aim_error_deg",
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
        "bonus_give_up_s",
        "bonus_forsake_s",
        "bonus_nearer_m",
        "bonus_by_it_m",
    ];

    /// How far from the water, an open drop or a railing a bot keeps the seats it shoves while the share under of her deck area is under water: SparMarginM with every deck dry, down to none once SparUntil are under. Only the sinking takes it away: every match plays to her end (ADR 0056).
    pub fn spar_margin(&self, under: f64) -> f64 {
        if under >= self.spar_until {
            return 0.0;
        }

        self.spar_margin_m * (1.0 - (under / self.spar_until))
    }

    /// A tier's profile, `bots/TIER.json` under the Data folder; `None` where there is no
    /// such file.
    pub fn for_tier(data_root: &str, tier: &str) -> Result<Option<BotProfile>, DataError> {
        let relative = format!("{}/{tier}.json", Self::DIRECTORY);
        if !Path::new(data_root).join(&relative).is_file() {
            return Ok(None);
        }

        let files = DataFiles::new(data_root);
        let value = files.file(&relative)?;
        BotLoaders::read_bot_profile(&value, &relative, Some(&files)).map(Some)
    }

    /// Every tier's name, easiest first, ties by name (a total order: the folder's own
    /// order is the machine's).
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

    /// A profile as this one is, its own.
    pub fn copy(&self) -> Arc<BotProfile> {
        Arc::new(self.clone())
    }

    /// This profile as a bot plays it on a ship whose decks' walk graph has so many zones: itself, or past BigShipZones a copy thinking every BigShipThinkPeriod.
    pub fn for_ship(self: &Arc<Self>, zones: i32) -> Arc<BotProfile> {
        if self.big_ship_zones <= 0 || zones <= self.big_ship_zones {
            return Arc::clone(self);
        }

        let mut big = (**self).clone();
        big.think_period = self.big_ship_think_period;
        Arc::new(big)
    }

    /// Its bonus range on a hull so many metres long: bonus_range_m up to bonus_range_hull_m (the
    /// steamer's, where the ranges were weighed), in proportion beyond, so a bot on the Titanic
    /// goes as far through her, for her size.
    pub fn bonus_range(&self, hull_length: f64) -> f64 {
        self.bonus_range_m * SimMath::max(1.0, hull_length / self.bonus_range_hull_m)
    }

    /// How much farther it looks for bonuses holding so many finds (BonusKind.finds): 1 and
    /// finder_range_share for each.
    pub fn finding(&self, finds: i32) -> f64 {
        1.0 + (self.finder_range_share * finds as f64)
    }

    /// What a bonus of a kind is worth to the tier, 0 for one its table leaves out. A kind read
    /// from the same file (BonusKind.ResourcePath) is the same kind, as the Godot game keeps a file
    /// once.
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

    /// A knob of Shares or NonNegative by its name, as the Godot game's get().
    pub fn get(&self, field: &str) -> f64 {
        match self.knob(field) {
            Some(value) => value,
            None => panic!("{field} is no knob of a bot's"),
        }
    }

    /// Sets a knob of Shares or NonNegative by its name, as the Godot game's set().
    pub fn set(&mut self, field: &str, value: f64) {
        match self.knob_mut(field) {
            Some(knob) => *knob = value,
            None => panic!("{field} is no knob of a bot's"),
        }
    }

    /// Every reason this profile cannot play; empty when it can. The Godot game reads each knob by its name; here Get does, a name it does not know refused where Godot's says it is no knob.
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
        "bonus_give_up_s" => bonus_give_up_s,
        "bonus_forsake_s" => bonus_forsake_s,
        "bonus_nearer_m" => bonus_nearer_m,
        "bonus_by_it_m" => bonus_by_it_m,
        "climb_across" => climb_across
    }
}
