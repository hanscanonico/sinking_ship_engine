//! A bot's difficulty (D10) — this and nothing else: §7's knobs, the weights its intents are
//! scored by, and what it perceives. The numbers live in Data/bots/*.json, one file per tier.
//!
//! Ported from the C# `Ai/BotProfile.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_kind::BonusKind;
use crate::data::bot_loaders::BotLoaders;
use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::prop_kinds::json_names;
use std::path::Path;
use std::sync::Arc;

/// A bot's difficulty (D10) — this and nothing else: §7's knobs, the weights its intents are scored by, and what it perceives. The numbers live in Data/bots/*.json, one file per tier.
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
    /// While the ship is level a bot spars: it charges nobody, holds a shove that would send a seat at the water, an open drop or a railing it could go over within SparMargin(), and lines up none at a drop nearer than that — a shove costs position, not a life. The margin shrinks as her deck area goes under and is gone once SparUntil of it is: the sinking makes the fight a fight to the death. It shrinks as the match goes on too, gone SparForS seconds after it went live, so a ship that stays level does not hold the last seats sparring for ever.
    pub spar_margin_m: f64,
    pub spar_until: f64,
    pub spar_for_s: f64,
    /// Sparring, a bot that has held its shove at one seat this many seconds running — a shove that would send it at a railing, say, backed into a corner — lets that seat be for SparReleaseS and goes at another (#776): it neither stands over it nor lets it go.
    pub spar_patience_s: f64,
    pub spar_release_s: f64,
    /// Down to this many seats left in the match — as the HUD counts them for every player — a bot spars no more and presses as hard as late in the sinking.
    pub hunt_at_seats: i32,
    /// Hunting them with none in sight, a bot looks again in a zone it stood in this many seconds ago (BotSearch, #737).
    pub search_forget_s: f64,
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
    /// The climb intent's weight: once the floor it stands on — its room's lowest corner, or the open deck where it stands — is less than this many metres above the sea, or, once RefugeFrom of the ship is under water, a portal on its way to its refuge lower than its feet is less than RefugeMarginM, the bot makes for its refuge.
    pub climb_margin_m: f64,
    pub refuge_margin_m: f64,
    /// A bot's refuge, where it climbs out and flees to: the highest ground it can reach — once the share RefugeFrom of her deck area is under water, the highest less RefugeRiseS seconds of how fast it has seen the water under each come up over its last RefugeWindowS (BotRefuge); a refuge once made for is kept through a lurch, and else unless another would stand RefugeKeepM higher: a heel swinging across by a little does not swap it.
    pub refuge_window_s: f64,
    pub refuge_rise_s: f64,
    pub refuge_keep_m: f64,
    pub refuge_from: f64,
    /// Once it and its target stand on its perch — its refuge or the highest ground — how far ahead of the target a bot aims, 0…1: this share of where the target's seen velocity carries it over the bot's reaction time. The last perch is fought for, not circled round.
    pub perch_lead: f64,
    /// Under survival (MatchRules.MatchGoal) a bot fights over the spot it stands on, once it sees RefugeFrom of the ship under water: going at a target neither in its refuge nor on its highest ground — or at anyone before then — scores this share of what it would, 0…1 — 0 leaves it be. Read only under survival.
    pub survival_hunt_scale: f64,
    /// How near, in metres, a seat in the sea must be for the bot to make it its target and guard the edge against its climbing out.
    pub guard_range_m: f64,
    /// Told of a lurch, a bot within this many metres of the side it will put down, or of an unrailed drop that way, walks away from it; any farther, it stays.
    pub ride_margin_m: f64,
    /// Whether a bot steps out of the path of a crate it sees sliding at it (SH10): the easy tier is caught by the cargo.
    pub dodges_cargo: bool,
    /// Once this share of her deck area is under water, a bot with its hands empty goes for the nearest lifebuoy it can walk to within BuoyRangeM (#273), scored BuoyWeight by that share against its other intents: the easy tier only when it is late; and one that steals charges a seat holding one, so as to take it as it falls.
    pub buoy_from: f64,
    pub buoy_weight: f64,
    pub buoy_range_m: f64,
    pub steals: bool,
    /// A bot goes below decks for a bonus aboard (#307) worth more to it than its own bonus, a walk of BonusRangeM or less away, scored BonusWeight times how much more it is worth — less, by up to BonusWalkShare of that, the farther it lies within that range — against its other intents, while the floor the bonus lies on, the floor of every room on its way and both ends of every portal there stand BonusMarginM or more above the water: the easy tier only near and well clear of it, the hard one deeper, later and farther. A bot climbs out of any floor nearer the sea than ClimbMarginM, so its bonus margin is never less (Problems). What a bonus of each kind is worth to it is BonusWorth's; a kind the table leaves out is worth nothing to it, and it never goes for one. BonusRangeM is its range on a hull BonusRangeHullM long or shorter; on a longer one it grows with her length (BonusRange).
    pub bonus_weight: f64,
    pub bonus_range_m: f64,
    pub bonus_range_hull_m: f64,
    pub bonus_walk_share: f64,
    pub bonus_margin_m: f64,
    /// What a bonus of each kind is worth, kind by kind in the file's order: the Godot game's Dictionary of kinds, read through WorthOf.
    pub bonus_worth: Vec<(Arc<BonusKind>, f64)>,
    /// How much better another intent or target must score than the bot's current one before it switches: what keeps it from dithering between two.
    pub hysteresis: f64,
    /// A bot sees a body only where no wall, deck or hull stands between their eyes, and hears one within HearingM through anything; it remembers where it last saw or heard one for MemorySeconds. Where either stands in a cell nothing lights (SH31), it sees no farther than DarkSightM, so the dark is as fair to it as to a player.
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
            spar_for_s: 0.0,
            spar_patience_s: 0.0,
            spar_release_s: 0.0,
            hunt_at_seats: 0,
            search_forget_s: 0.0,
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
    ];

    pub const NON_NEGATIVE: &'static [&str] = &[
        "aim_error_deg",
        "edge_margin_m",
        "late_hunt_gain",
        "spar_margin_m",
        "spar_for_s",
        "spar_patience_s",
        "spar_release_s",
        "search_forget_s",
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
    ];

    /// How far from the water, an open drop or a railing a bot keeps the seats it shoves while the share under of her deck area is under water, liveS seconds after the match went live: SparMarginM with every deck dry as it goes live, down to none once SparUntil are under or SparForS has gone by, whichever is nearer.
    pub fn spar_margin(&self, under: f64, live_s: f64) -> f64 {
        todo!()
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
        todo!()
    }

    /// This profile as a bot plays it on a ship whose decks' walk graph has so many zones: itself, or past BigShipZones a copy thinking every BigShipThinkPeriod.
    pub fn for_ship(&self, zones: i32) -> Arc<BotProfile> {
        todo!()
    }

    /// Its bonus range on a hull so many metres long (ShipStructure.Length): BonusRangeM on one no longer than BonusRangeHullM — the steamer's, which the ranges were weighed on — and in proportion to her length on a longer one, so that a bot on the Titanic goes as far through her, for her size, as one on the steamer does (#340).
    pub fn bonus_range(&self, hull_length: f64) -> f64 {
        todo!()
    }

    /// What a bonus of a kind is worth to the tier, nothing for one its table leaves out. The Godot game keeps each file's resource once, so the kind a match's bonus rules name is the very one the profile's table does; here each file read is a kind of its own, and one read from the same file (BonusKind.ResourcePath) is that kind too.
    pub fn worth_of(&self, kind: &Arc<BonusKind>) -> f64 {
        todo!()
    }

    /// A knob of Shares or NonNegative by its name, as the Godot game's get().
    pub fn get(&self, field: &str) -> f64 {
        todo!()
    }

    /// Sets a knob of Shares or NonNegative by its name, as the Godot game's set().
    pub fn set(&mut self, field: &str, value: f64) {
        todo!()
    }

    /// Every reason this profile cannot play; empty when it can. The Godot game reads each knob by its name; here Get does, a name it does not know refused where Godot's says it is no knob.
    pub fn problems(&self) -> Vec<String> {
        todo!()
    }
}
