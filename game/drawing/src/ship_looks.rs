//! What each ship looks like that is hers alone (ADR 0065), from `data/ships.json`.

use crate::livery::{Scheme, Srgb};
use sim::data::{Json, JsonKind, JsonValue};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const TEXT: &str = include_str!("../data/ships.json");

/// What she sails for: what lies about her decks and flies over them (`deck_life`, `flags`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trade {
    /// Bare.
    #[default]
    None,
    Harbour,
    Fishing,
    Excursion,
    Sail,
    Cargo,
    Liner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipLooks {
    pub scheme: Scheme,
    /// Her decks are a passenger's promenade, with benches along her houses.
    pub benches: bool,
    /// Her crew below keep no sea chests in their berths and messes.
    pub liner: bool,
    /// The walls of the rooms no other family dresses dressed (`room_dressing`).
    pub room_dressing: bool,
    pub trade: Trade,
}

#[derive(Clone, Debug)]
pub struct Looks {
    pub paints: BTreeMap<String, Srgb>,
    pub ships: BTreeMap<String, ShipLooks>,
    pub unlisted: ShipLooks,
}

impl Looks {
    /// Hers, else those of the ship she is a variant of (`titanic_britannic`), else `unlisted`.
    pub fn of(&self, name: &str) -> &ShipLooks {
        if let Some(looks) = self.ships.get(name) {
            return looks;
        }
        self.ships
            .iter()
            .filter(|(ship, _)| {
                name.strip_prefix(ship.as_str())
                    .is_some_and(|rest| rest.starts_with('_'))
            })
            .max_by_key(|(ship, _)| ship.len())
            .map_or(&self.unlisted, |(_, looks)| looks)
    }
}

pub fn all() -> &'static Looks {
    static LOOKS: OnceLock<Looks> = OnceLock::new();
    LOOKS.get_or_init(|| read(TEXT).unwrap_or_else(|e| panic!("drawing/data/ships.json: {e}")))
}

pub fn of(name: &str) -> &'static ShipLooks {
    all().of(name)
}

/// An unknown field or paint, or a value of the wrong kind, is refused, saying where.
pub fn read(text: &str) -> Result<Looks, String> {
    let root = Json::parse(text).map_err(|e| e.to_string())?;
    known(&root, "", &["paints", "unlisted", "ships"])?;
    let mut paints = BTreeMap::new();
    for (name, value) in &object(field(&root, "paints")?, "paints")?.fields {
        paints.insert(name.clone(), colour(value, &format!("paints.{name}"))?);
    }
    let unlisted = ship(field(&root, "unlisted")?, "unlisted", &paints)?;
    let mut ships = BTreeMap::new();
    for (name, value) in &object(field(&root, "ships")?, "ships")?.fields {
        ships.insert(
            name.clone(),
            ship(value, &format!("ships.{name}"), &paints)?,
        );
    }
    Ok(Looks {
        paints,
        ships,
        unlisted,
    })
}

fn field<'a>(value: &'a JsonValue, name: &str) -> Result<&'a JsonValue, String> {
    value.field(name).ok_or_else(|| format!("no {name}"))
}

fn object<'a>(value: &'a JsonValue, at: &str) -> Result<&'a JsonValue, String> {
    match value.kind {
        JsonKind::Object => Ok(value),
        _ => Err(format!("{at}: not an object")),
    }
}

fn known(value: &JsonValue, at: &str, names: &[&str]) -> Result<(), String> {
    match value.names().find(|name| !names.contains(name)) {
        Some(name) => Err(format!("{at}: no field {name} is known here")),
        None => Ok(()),
    }
}

fn number(value: &JsonValue, at: &str) -> Result<f32, String> {
    match value.kind {
        JsonKind::Number => Ok(value.number as f32),
        _ => Err(format!("{at}: not a number")),
    }
}

fn colour(value: &JsonValue, at: &str) -> Result<Srgb, String> {
    match (&value.kind, value.items.len()) {
        (JsonKind::Array, 3) => Ok([
            number(&value.items[0], at)?,
            number(&value.items[1], at)?,
            number(&value.items[2], at)?,
        ]),
        _ => Err(format!("{at}: not three numbers")),
    }
}

fn paint(value: &JsonValue, at: &str, paints: &BTreeMap<String, Srgb>) -> Result<Srgb, String> {
    match value.kind {
        JsonKind::String => paints
            .get(&value.text)
            .copied()
            .ok_or_else(|| format!("{at}: no paint {:?}", value.text)),
        _ => Err(format!("{at}: not a paint's name")),
    }
}

/// `{ "paint": …, "wide": … }`, the measures in the order named.
fn painted<const N: usize>(
    value: &JsonValue,
    at: &str,
    measures: [&str; N],
    paints: &BTreeMap<String, Srgb>,
) -> Result<(Srgb, [f32; N]), String> {
    let mut names = vec!["paint"];
    names.extend(measures);
    known(object(value, at)?, at, &names)?;
    let mut read = [0.0; N];
    for (slot, measure) in read.iter_mut().zip(measures) {
        *slot = number(field(value, measure)?, &format!("{at}.{measure}"))?;
    }
    Ok((paint(field(value, "paint")?, at, paints)?, read))
}

fn words(value: Option<&JsonValue>, at: &str) -> Result<&'static str, String> {
    match value {
        None => Ok(""),
        Some(v) if v.kind == JsonKind::String => Ok(Box::leak(v.text.clone().into_boxed_str())),
        Some(_) => Err(format!("{at}: not words")),
    }
}

fn flag(value: Option<&JsonValue>, at: &str) -> Result<bool, String> {
    match value {
        None => Ok(false),
        Some(v) if v.kind == JsonKind::Bool => Ok(v.flag),
        Some(_) => Err(format!("{at}: not true or false")),
    }
}

fn trade(value: Option<&JsonValue>, at: &str) -> Result<Trade, String> {
    Ok(match words(value, at)? {
        "" => Trade::None,
        "harbour" => Trade::Harbour,
        "fishing" => Trade::Fishing,
        "excursion" => Trade::Excursion,
        "sail" => Trade::Sail,
        "cargo" => Trade::Cargo,
        "liner" => Trade::Liner,
        other => return Err(format!("{at}: no trade {other:?}")),
    })
}

fn ship(value: &JsonValue, at: &str, paints: &BTreeMap<String, Srgb>) -> Result<ShipLooks, String> {
    const FIELDS: [&str; 17] = [
        "age",
        "hull",
        "bottom",
        "house",
        "funnel",
        "funnel_top",
        "sheer_line",
        "boot_top",
        "upper",
        "bow",
        "stern",
        "port_of",
        "lettering",
        "benches",
        "liner",
        "room_dressing",
        "trade",
    ];
    known(object(value, at)?, at, &FIELDS)?;
    let tint = |name: &str| {
        value
            .field(name)
            .map(|v| paint(v, &format!("{at}.{name}"), paints))
            .transpose()
    };
    let sheer_line = value
        .field("sheer_line")
        .map(|v| painted(v, &format!("{at}.sheer_line"), ["wide", "under"], paints))
        .transpose()?
        .map(|(c, [wide, under])| (c, wide, under));
    let boot_top = value
        .field("boot_top")
        .map(|v| painted(v, &format!("{at}.boot_top"), ["up"], paints))
        .transpose()?
        .map(|(c, [up])| (c, up));
    let upper = value
        .field("upper")
        .map(|v| painted(v, &format!("{at}.upper"), ["over"], paints))
        .transpose()?
        .map(|(c, [over])| (c, over));
    let lettering = match tint("lettering")? {
        Some(c) => c,
        None => *paints
            .get("letter_white")
            .ok_or_else(|| "no paint letter_white, the lettering's own".to_owned())?,
    };
    Ok(ShipLooks {
        scheme: Scheme {
            hull: tint("hull")?,
            bottom: tint("bottom")?,
            house: tint("house")?,
            funnel: tint("funnel")?,
            funnel_top: tint("funnel_top")?,
            sheer_line,
            boot_top,
            upper,
            age: number(field(value, "age")?, &format!("{at}.age"))?,
            bow: words(value.field("bow"), &format!("{at}.bow"))?,
            stern: words(value.field("stern"), &format!("{at}.stern"))?,
            port_of: words(value.field("port_of"), &format!("{at}.port_of"))?,
            lettering,
        },
        benches: flag(value.field("benches"), &format!("{at}.benches"))?,
        liner: flag(value.field("liner"), &format!("{at}.liner"))?,
        room_dressing: flag(value.field("room_dressing"), &format!("{at}.room_dressing"))?,
        trade: trade(value.field("trade"), &format!("{at}.trade"))?,
    })
}
