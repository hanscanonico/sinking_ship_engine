//! The match's test data (P4): the parts of C#'s `TestData` its tests read — the rules, the
//! bonus kinds and bonus rules — each loaded as C# loads it.

use indexmap::IndexMap;
use sim::bonus_kind::BonusKind;
use sim::bonus_rules::BonusRules;
use sim::brawl_rules::BrawlRules;
use sim::data::data_files::DataFiles;
use sim::data::rules_loaders::RulesLoaders;
use sim::match_rules::MatchRules;
use std::sync::{Arc, Mutex, OnceLock};

/// The Data folder, as text.
pub fn root() -> String {
    super::data_root().to_string_lossy().into_owned()
}

/// The brawl rules, loaded anew (C#'s `TestData.Rules()`).
pub fn rules() -> BrawlRules {
    BrawlRules::load_default(&root()).expect("brawl rules")
}

/// The brawl rules as the reference had them, for its goldens: no scrambling, no holds caught
/// (ADR 0106), no fine steps (ADR 0110).
pub fn reference_rules() -> BrawlRules {
    let mut rules = rules();
    rules.scramble_and_hang = false;
    rules.fast_radii = f64::INFINITY;
    rules
}

/// A match rules file by name (C#'s `TestData.MatchRules`), loaded anew.
pub fn match_rules(name: &str) -> Arc<MatchRules> {
    Arc::new(MatchRules::load(&root(), &format!("match/{name}.json")).expect("match rules"))
}

/// A kind of bonus of the Data folder's (Data/bonuses/NAME.json), the one object every test
/// reads, as the Godot game's load hands out one resource a file.
pub fn bonus_kind_named(name: &str) -> Arc<BonusKind> {
    static KINDS: OnceLock<Mutex<IndexMap<String, Arc<BonusKind>>>> = OnceLock::new();
    let kinds = KINDS.get_or_init(|| Mutex::new(IndexMap::new()));
    let mut kinds = kinds.lock().unwrap();
    if let Some(kind) = kinds.get(name) {
        return Arc::clone(kind);
    }

    let relative = format!("bonuses/{name}.json");
    let value = DataFiles::new(root())
        .file(&relative)
        .expect("a bonus kind");
    let mut kind = RulesLoaders::read_bonus_kind(&value, &relative).expect("a bonus kind");
    kind.resource_path = relative;
    let kind = Arc::new(kind);
    kinds.insert(name.to_string(), Arc::clone(&kind));
    kind
}

pub fn double_life() -> Arc<BonusKind> {
    bonus_kind_named("double_life")
}

pub fn high_jump() -> Arc<BonusKind> {
    bonus_kind_named("high_jump")
}

pub fn steady() -> Arc<BonusKind> {
    bonus_kind_named("steady")
}

pub fn strong_arms() -> Arc<BonusKind> {
    bonus_kind_named("strong_arms")
}

pub fn sure_footing() -> Arc<BonusKind> {
    bonus_kind_named("sure_footing")
}

/// SimFixtures.plain_kind: a kind of bonus of Double life's size that gives nothing, a test's
/// second kind.
pub fn plain_kind() -> BonusKind {
    BonusKind {
        title: "Plain".into(),
        radius: double_life().radius,
        height: double_life().height,
        ..BonusKind::default()
    }
}

/// Bonus rules of `kinds` (Double life alone when none), all as likely: the first `first` seconds
/// in, then every `interval` give or take `jitter`; at spots alone, none knocked loose, dropped,
/// spilled or afloat — the reference's rules, before ADR 0104 and 0105 — unless a test sets them.
pub fn bonus_rules_of(
    first: f64,
    interval: f64,
    jitter: f64,
    kinds: Option<Vec<Arc<BonusKind>>>,
) -> BonusRules {
    let playing = match kinds {
        Some(kinds) if !kinds.is_empty() => kinds,
        _ => vec![double_life()],
    };
    BonusRules {
        odds: vec![1.0; playing.len()],
        kinds: playing,
        first,
        interval,
        jitter,
        ..BonusRules::default()
    }
}

/// The shipped kinds on the reference's supply — the first 20 s in, then every 45 s give or take
/// 15 s, at spots alone, nothing loose — for the Unity goldens, recorded before ADR 0104 and 0105.
pub fn reference_bonus_rules() -> BonusRules {
    let loaded = RulesLoaders::read_bonus_rules(
        &super::flooding::file("rules/bonuses.json"),
        "rules/bonuses.json",
        Some(&DataFiles::new(root())),
    )
    .unwrap_or_else(|error| panic!("{error}"));
    BonusRules {
        kinds: loaded.kinds,
        odds: loaded.odds,
        first: 20.0,
        interval: 45.0,
        jitter: 15.0,
        ..BonusRules::default()
    }
}

/// SimFixtures.bonus_rules_copy: a copy of some rules and of each of their kinds.
pub fn bonus_rules_copy(rules: &BonusRules) -> BonusRules {
    let mut copy = (*rules.copy()).clone();
    copy.kinds = rules.kinds.iter().map(|kind| kind.copy()).collect();
    copy
}
