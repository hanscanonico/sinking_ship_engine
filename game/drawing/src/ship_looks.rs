//! What each ship looks like that is hers alone (ADR 0065), from `data/ships.json`.

use crate::bulwark::{BulwarkLooks, Stretch, Sweep};
use crate::cut_letters::{CutLine, CutLooks};
use crate::livery::{Scheme, Srgb, WhiteLine};
use crate::spars::{FunnelLooks, MastLooks};
use crate::stern_frame::{FrameLooks, Screw};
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
    /// Her ports and windows stand where her builders drew them (`traced_lights`).
    pub traced_lights: bool,
    /// Her boats stand under Welin's davits (`quadrant_davits`), not round-bar ones.
    pub quadrant_davits: bool,
    /// Her houses are white from deck to roof, their windows of teak, a rail along their walls.
    pub white_houses: bool,
    /// None: upright and round, as her data has them.
    pub funnels: Option<FunnelLooks>,
    pub masts: Option<MastLooks>,
    /// None: every deck of hers has open rails.
    pub bulwarks: Option<BulwarkLooks>,
    pub trade: Trade,
    /// Where her trade's things stand by her walls; none said, on every deck.
    pub wares_on: &'static [Stretch],
    /// None: a rudder and a screw to her draft, and a counter shaped for her.
    pub stern_frame: Option<FrameLooks>,
    /// Her hawse (x, y); none said, to her draft under her forecastle.
    pub hawse: Option<[f64; 2]>,
    /// None: her name is painted on her side (`livery`).
    pub cut_letters: Option<CutLooks>,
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

fn white_line(value: &JsonValue, at: &str) -> Result<WhiteLine, String> {
    known(object(value, at)?, at, &["low", "bow", "stern", "gilt"])?;
    let place = |name: &str| {
        let place = field(value, name)?;
        match (&place.kind, place.items.as_slice()) {
            (JsonKind::Array, [along, over])
                if along.kind == JsonKind::Number && over.kind == JsonKind::Number =>
            {
                Ok([along.number, over.number])
            }
            _ => Err(format!("{at}.{name}: not two numbers")),
        }
    };
    let line = WhiteLine {
        low: place("low")?,
        bow: place("bow")?,
        stern: place("stern")?,
        gilt: number(field(value, "gilt")?, &format!("{at}.gilt"))? as f64,
    };
    if line.stern[0] < line.low[0] && line.low[0] < line.bow[0] {
        Ok(line)
    } else {
        Err(format!("{at}: its lowest is not between her ends"))
    }
}

fn measures<const N: usize>(
    value: &JsonValue,
    at: &str,
    names: [&str; N],
) -> Result<[f64; N], String> {
    known(object(value, at)?, at, &names)?;
    let mut read = [0.0; N];
    for (slot, name) in read.iter_mut().zip(names) {
        *slot = measure(value, name, at)?;
    }
    Ok(read)
}

fn measure(value: &JsonValue, name: &str, at: &str) -> Result<f64, String> {
    let value = field(value, name)?;
    match value.kind {
        JsonKind::Number => Ok(value.number),
        _ => Err(format!("{at}.{name}: not a number")),
    }
}

fn rows<T>(
    value: &JsonValue,
    at: &str,
    names: &[&str],
    row: impl Fn(&JsonValue, &str) -> Result<T, String>,
) -> Result<&'static [T], String> {
    let mut read = Vec::new();
    for (index, item) in value.items.iter().enumerate() {
        let at = format!("{at}[{index}]");
        known(object(item, &at)?, &at, names)?;
        read.push(row(item, &at)?);
    }
    Ok(Box::leak(read.into_boxed_slice()))
}

fn stretch(value: &JsonValue, at: &str) -> Result<Stretch, String> {
    Ok(Stretch {
        deck: words(value.field("deck"), &format!("{at}.deck"))?,
        from: measure(value, "from", at)?,
        to: measure(value, "to", at)?,
    })
}

fn stretches(value: &JsonValue, at: &str) -> Result<&'static [Stretch], String> {
    rows(value, at, &["deck", "from", "to"], stretch)
}

fn bulwarks(value: &JsonValue, at: &str) -> Result<BulwarkLooks, String> {
    known(object(value, at)?, at, &["plated", "sweeps", "banded"])?;
    let stretches = |name: &str| stretches(field(value, name)?, &format!("{at}.{name}"));
    let (sweeps, over) = (field(value, "sweeps")?, format!("{at}.sweeps"));
    Ok(BulwarkLooks {
        plated: stretches("plated")?,
        sweeps: rows(sweeps, &over, &["deck", "from", "to", "up"], |row, at| {
            Ok(Sweep {
                on: stretch(row, at)?,
                up: row
                    .field("up")
                    .map(|_| measure(row, "up", at))
                    .transpose()?,
            })
        })?,
        banded: stretches("banded")?,
    })
}

fn numbers<const N: usize>(value: &JsonValue, at: &str) -> Result<[f64; N], String> {
    let read: Vec<f64> = value
        .items
        .iter()
        .filter(|item| item.kind == JsonKind::Number)
        .map(|item| item.number)
        .collect();
    let all = read.len() == value.items.len();
    <[f64; N]>::try_from(read)
        .ok()
        .filter(|_| all)
        .ok_or_else(|| format!("{at}: not {N} numbers"))
}

fn stern_frame(value: &JsonValue, at: &str) -> Result<FrameLooks, String> {
    const FIELDS: [&str; 6] = ["rudder", "arms", "hinges", "post", "aperture", "screws"];
    known(object(value, at)?, at, &FIELDS)?;
    let list = |name: &str| Ok::<_, String>((field(value, name)?, format!("{at}.{name}")));
    let heights = |name: &str| {
        let (list, at) = list(name)?;
        let read: Result<Vec<f64>, String> = list
            .items
            .iter()
            .map(|item| number(item, &at).map(f64::from))
            .collect();
        Ok::<&'static [f64], String>(Box::leak(read?.into_boxed_slice()))
    };
    let (edge, over) = list("rudder")?;
    let edge: Result<Vec<[f64; 2]>, String> =
        edge.items.iter().map(|item| numbers(item, &over)).collect();
    let edge = edge?;
    if edge.len() < 2 || edge.windows(2).any(|pair| pair[1][1] <= pair[0][1]) {
        return Err(format!("{over}: not from its heel up to its head"));
    }
    let (post, over_post) = list("post")?;
    let (aperture, over_aperture) = list("aperture")?;
    let (screws, over_screws) = list("screws")?;
    Ok(FrameLooks {
        rudder: Box::leak(edge.into_boxed_slice()),
        arms: heights("arms")?,
        hinges: heights("hinges")?,
        post: numbers(post, &over_post)?,
        aperture: numbers(aperture, &over_aperture)?,
        screws: rows(screws, &over_screws, &["at", "reach"], |row, at| {
            Ok(Screw {
                at: numbers(field(row, "at")?, &format!("{at}.at"))?,
                reach: measure(row, "reach", at)?,
            })
        })?,
    })
}

fn cut_letters(value: &JsonValue, at: &str) -> Result<CutLooks, String> {
    const FIELDS: [&str; 4] = ["bows", "bow_middle", "stern", "port_of"];
    known(object(value, at)?, at, &FIELDS)?;
    let line = |name: &str| {
        let at = format!("{at}.{name}");
        let [high, under, apart] = measures(field(value, name)?, &at, ["high", "under", "apart"])?;
        Ok::<_, String>(CutLine { high, under, apart })
    };
    Ok(CutLooks {
        bows: line("bows")?,
        bow_middle: measure(value, "bow_middle", at)?,
        stern: line("stern")?,
        port_of: line("port_of")?,
    })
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
    const FIELDS: [&str; 28] = [
        "age",
        "hull",
        "bottom",
        "house",
        "funnel",
        "funnel_top",
        "sheer_line",
        "white_line",
        "boot_top",
        "upper",
        "bow",
        "stern",
        "port_of",
        "lettering",
        "benches",
        "liner",
        "room_dressing",
        "traced_lights",
        "quadrant_davits",
        "white_houses",
        "funnels",
        "masts",
        "bulwarks",
        "trade",
        "wares_on",
        "stern_frame",
        "hawse",
        "cut_letters",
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
    let white_line = value
        .field("white_line")
        .map(|v| white_line(v, &format!("{at}.white_line")))
        .transpose()?;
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
    let funnels = value
        .field("funnels")
        .map(|v| {
            let names = ["rake", "long", "wide", "black"];
            measures(v, &format!("{at}.funnels"), names)
        })
        .transpose()?
        .map(|[rake, long, wide, black]| FunnelLooks {
            rake,
            long,
            wide,
            black,
        });
    let masts = value
        .field("masts")
        .map(|v| {
            let names = ["rake", "truck", "foot", "head", "nest", "light"];
            measures(v, &format!("{at}.masts"), names)
        })
        .transpose()?
        .map(|[rake, truck, foot, head, nest, light]| MastLooks {
            rake,
            truck,
            foot,
            head,
            nest,
            light,
        });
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
            white_line,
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
        traced_lights: flag(value.field("traced_lights"), &format!("{at}.traced_lights"))?,
        quadrant_davits: flag(
            value.field("quadrant_davits"),
            &format!("{at}.quadrant_davits"),
        )?,
        white_houses: flag(value.field("white_houses"), &format!("{at}.white_houses"))?,
        funnels,
        masts,
        bulwarks: value
            .field("bulwarks")
            .map(|v| bulwarks(v, &format!("{at}.bulwarks")))
            .transpose()?,
        trade: trade(value.field("trade"), &format!("{at}.trade"))?,
        wares_on: value
            .field("wares_on")
            .map(|v| stretches(v, &format!("{at}.wares_on")))
            .transpose()?
            .unwrap_or_default(),
        stern_frame: value
            .field("stern_frame")
            .map(|v| stern_frame(v, &format!("{at}.stern_frame")))
            .transpose()?,
        hawse: value
            .field("hawse")
            .map(|v| numbers(v, &format!("{at}.hawse")))
            .transpose()?,
        cut_letters: value
            .field("cut_letters")
            .map(|v| cut_letters(v, &format!("{at}.cut_letters")))
            .transpose()?,
    })
}
