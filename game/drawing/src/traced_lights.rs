//! Her ports and windows where her builders drew them (ADR 0385): drawn only, no way for the sea.

use crate::ship_looks;
use sim::data::{Json, JsonKind, JsonValue};
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::vec3::Vec3;
use std::sync::OnceLock;

const TEXT: &str = include_str!("../data/titanic_lights.json");

/// Under half her decks' height: a row of her data's ports takes in its own deck's alone.
const SAME_DECK: f64 = 1.25;

/// The deck whose windows are cut in her promenade's screen, not set on her shell.
const SCREEN: &str = "A";

/// Metres; `x` along her, `y` up from her datum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub x: f64,
    pub y: f64,
    pub wide: f64,
    pub high: f64,
    pub window: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TracedLights {
    /// On her port side, then on her starboard.
    pub sides: [Vec<Light>; 2],
    /// In her promenade's screen, alike on both sides.
    pub screen: Vec<Light>,
}

pub fn of(layout: &ShipLayout) -> Option<&'static TracedLights> {
    static LIGHTS: OnceLock<TracedLights> = OnceLock::new();
    ship_looks::of(&layout.resource_name)
        .traced_lights
        .then(|| {
            LIGHTS.get_or_init(|| {
                read(TEXT).unwrap_or_else(|e| panic!("drawing/data/titanic_lights.json: {e}"))
            })
        })
}

pub fn read(text: &str) -> Result<TracedLights, String> {
    let root = Json::parse(text).map_err(|e| e.to_string())?;
    let mut lights = TracedLights::default();
    for (list, window) in [("ports", false), ("windows", true)] {
        let rows = root.field(list).ok_or_else(|| format!("no {list}"))?;
        for (index, row) in rows.items.iter().enumerate() {
            let at = format!("{list}[{index}]");
            let size = |name: &str| number(row.field(name), &format!("{at}.{name}"));
            let (wide, high) = if window {
                (size("wide")?, size("high")?)
            } else {
                (size("glass")?, size("glass")?)
            };
            let side = if window { size("side")? } else { 0.0 };
            let places = row.field("at").ok_or_else(|| format!("{at}: no at"))?;
            for place in &places.items {
                let [x, y] = place.items.as_slice() else {
                    return Err(format!("{at}.at: not a place"));
                };
                let light = Light {
                    x: number(Some(x), &at)?,
                    y: number(Some(y), &at)?,
                    wide,
                    high,
                    window,
                };
                if row.field("deck").is_some_and(|deck| deck.text == SCREEN) {
                    lights.screen.push(light);
                    continue;
                }
                for (which, way) in [(0, -1.0), (1, 1.0)] {
                    if side == 0.0 || side == way {
                        lights.sides[which].push(light);
                    }
                }
            }
        }
    }
    for side in &mut lights.sides {
        side.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    }
    Ok(lights)
}

fn number(value: Option<&JsonValue>, at: &str) -> Result<f64, String> {
    match value {
        Some(value) if value.kind == JsonKind::Number => Ok(value.number),
        _ => Err(format!("{at}: not a number")),
    }
}

fn within(light: &Light, opening: &ShipOpening) -> bool {
    !light.window
        && (light.x - opening.centre.x).abs() <= opening.size.x * 0.5
        && (light.y - opening.centre.y).abs() <= SAME_DECK
}

fn takes_traced(opening: &ShipOpening) -> bool {
    opening.kind == OpeningKind::Porthole
        && opening.facing() == 2
        && opening.joins.iter().any(|join| join == ShipOpening::SEA)
}

/// The ports her builders drew where a row of her data's runs; None where they drew none.
pub fn ports_of(layout: &ShipLayout, opening: &ShipOpening) -> Option<Vec<ShipOpening>> {
    let lights = of(layout)?;
    if !takes_traced(opening) {
        return None;
    }
    let side = &lights.sides[usize::from(opening.centre.z > 0.0)];
    let ports: Vec<ShipOpening> = side
        .iter()
        .filter(|light| within(light, opening))
        .map(|light| {
            let mut port = opening.copy();
            port.centre = Vec3::new(light.x, light.y, opening.centre.z);
            port.size = Vec3::new(light.wide, light.high, 0.0);
            port.area = 0.0;
            port
        })
        .collect();
    (!ports.is_empty()).then_some(ports)
}

/// How far in from her shell a lining may stand and still be its inside, and how near a light.
const LINING: f64 = 1.0;
const BESIDE: f64 = 6.0;

/// A wall lining her side is lit by what her builders drew there, and by no window of its own.
pub fn lines_her_side(layout: &ShipLayout, face: &Face) -> bool {
    let (Some(lights), Some(structure)) = (of(layout), layout.structure.as_deref()) else {
        return false;
    };
    if !face.along_x {
        return false;
    }
    let (x, y) = (
        (face.from + face.to) * 0.5,
        (face.wall.bottom + face.wall.top) * 0.5,
    );
    let starboard = face.plane > 0.0;
    let breadth = structure.half_breadth(x, y, if starboard { 1 } else { -1 });
    (0.0..LINING).contains(&(breadth - face.plane.abs()))
        && lights.sides[usize::from(starboard)].iter().any(|light| {
            (light.y - y).abs() <= SAME_DECK
                && light.x > face.from - BESIDE
                && light.x < face.to + BESIDE
        })
}

/// Those no row of her data's takes in, each on her side.
pub fn others(layout: &ShipLayout) -> Vec<ShipOpening> {
    let (Some(lights), Some(structure)) = (of(layout), layout.structure.as_deref()) else {
        return Vec::new();
    };
    let rows: Vec<&ShipOpening> = structure
        .openings
        .iter()
        .filter(|opening| takes_traced(opening))
        .collect();
    let mut others = Vec::new();
    for (side, lights) in lights.sides.iter().enumerate() {
        let way = if side == 0 { -1 } else { 1 };
        for (index, light) in lights.iter().enumerate() {
            let taken = rows
                .iter()
                .any(|row| (row.centre.z > 0.0) == (way > 0) && within(light, row));
            let breadth = structure.half_breadth(light.x, light.y, way);
            if taken || breadth <= 0.0 {
                continue;
            }
            others.push(ShipOpening {
                name: format!("traced light {side} {index}"),
                kind: if light.window {
                    OpeningKind::Window
                } else {
                    OpeningKind::Porthole
                },
                joins: vec![ShipOpening::SEA.to_owned()],
                centre: Vec3::new(light.x, light.y, breadth * way as f64),
                size: Vec3::new(light.wide, light.high, 0.0),
                ..ShipOpening::default()
            });
        }
    }
    others
}

#[derive(Clone, Debug)]
pub struct Face {
    pub wall: ShipBlocker,
    /// Runs along her length, looking to a side; else across her, looking fore or aft.
    pub along_x: bool,
    /// ±1 along the axis across the wall.
    pub side: i32,
    pub plane: f64,
    pub from: f64,
    pub to: f64,
    /// Else a casing's, solid.
    pub room: bool,
}
