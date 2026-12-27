//! Her outside paint (ADR 0038): `u` along her, heights over her boot line but her ports' `v`.

use crate::hull_drawing::{self, BOOT_ABOVE, TRANSOM_U};
use crate::hull_gear::HullGear;
use crate::hull_shape::HullShape;
use crate::room_kind::RoomKind;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};

/// sRGB, 0..1.
pub type Srgb = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub from: f32,
    pub to: f32,
    pub colour: Srgb,
}

/// Her scuppers: a stain to each pitch from `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scuppers {
    pub v: f32,
    pub from: f32,
    pub to: f32,
    pub pitch: f32,
}

/// Ports side by side along her at much one height; `side`: 1 starboard, -1 port, 0 both.
#[derive(Clone, Debug, PartialEq)]
pub struct PortRow {
    /// Each one's middle on her paint, (u, v), in order along her.
    pub ports: Vec<[f32; 2]>,
    /// Drawn at every distance, else only far off, where their models are too small.
    pub near: bool,
    pub side: i32,
}

impl PortRow {
    /// Its lowest port's v and its highest's.
    pub fn span(&self) -> [f32; 2] {
        self.ports
            .iter()
            .fold([f32::INFINITY, f32::NEG_INFINITY], |span, port| {
                [span[0].min(port[1]), span[1].max(port[1])]
            })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lettered {
    pub words: String,
    pub at: f32,
    pub foot: f32,
    pub height: f32,
}

/// Roman numerals a foot apart up from her keel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    pub fore: f32,
    pub aft: f32,
    pub keel: f32,
    pub top: f32,
}

/// Her white's foot on two parabolas from its lowest, a gilt line along under it (ADR 0385).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WhiteLine {
    /// Each (along her, metres over her waterline): in her own space, so her pieces keep it.
    pub low: [f64; 2],
    pub bow: [f64; 2],
    pub stern: [f64; 2],
    pub gilt: f64,
}

impl WhiteLine {
    /// Metres over her waterline.
    pub fn over_water(&self, x: f64) -> f64 {
        let end = if x >= self.low[0] {
            self.bow
        } else {
            self.stern
        };
        let share = (x - self.low[0]) / (end[0] - self.low[0]);
        self.low[1] + (end[1] - self.low[1]) * share * share
    }
}

/// Tints over Unity's paints where they differ (None keeps it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scheme {
    pub hull: Option<Srgb>,
    pub bottom: Option<Srgb>,
    pub house: Option<Srgb>,
    pub funnel: Option<Srgb>,
    pub funnel_top: Option<Srgb>,
    /// Colour, width, and how far its top stands under her black's top.
    pub sheer_line: Option<(Srgb, f32, f32)>,
    pub white_line: Option<WhiteLine>,
    /// A boot-topping: up so far from her boot line.
    pub boot_top: Option<(Srgb, f32)>,
    /// From so high over her waterline up.
    pub upper: Option<(Srgb, f32)>,
    /// 0 new paint, 1 a working ship's, 2 rust-streaked.
    pub age: f32,
    pub bow: &'static str,
    pub stern: &'static str,
    pub port_of: &'static str,
    pub lettering: Srgb,
}

pub const DRAFT_WHITE: Srgb = [0.9, 0.9, 0.86];

/// From `data/ships.json` (`ship_looks`).
pub fn scheme(name: &str) -> Scheme {
    crate::ship_looks::of(name).scheme
}

/// A name's height per metre of her length (a Titanic's 0.46 m), and the least and most.
pub(crate) const NAME_PER_LENGTH: f64 = 0.0017;
pub(crate) const NAME_LEAST: f64 = 0.28;
pub(crate) const NAME_MOST: f64 = 0.46;
/// In her length.
pub(crate) const NAME_FROM_STEM: f64 = 0.045;
/// Capitals' top under her sheer, in their height, and at least in metres.
pub(crate) const NAME_UNDER_SHEER: f64 = 2.0;
pub(crate) const NAME_UNDER_LEAST: f64 = 0.35;
pub(crate) const TRANSOM_CLEAR: f64 = 0.3;
pub(crate) const OVER_WATER: f64 = 0.5;

/// As the kit's port, so the rows drawn far match the models near.
pub(crate) const PORT_RADIUS: f32 = 0.2;
pub(crate) const PORT_RIM: f32 = 0.045;
/// Ports for rooms with none of her data: up over the floor, apart, and side reach.
pub(crate) const PORT_UP: f64 = 1.35;
pub(crate) const PORT_PITCH: f32 = 2.2;
pub(crate) const SIDE_REACH: f64 = 1.2;
pub const PORT_CLEAR: f64 = 0.6;
pub(crate) const ROW_MERGE: f64 = 0.3;
/// The client's livery block holds this many rows, and this many ports in them all.
pub const ROWS: usize = 24;
pub const PLACES: usize = 512;
/// The next port along a row stands no further over or under the last.
const ROW_CLIMB: f32 = 0.35;

/// Under her black's top, apart, and in from her ends.
pub(crate) const SCUPPER_DOWN: f64 = 0.12;
pub(crate) const SCUPPER_PITCH: f32 = 4.5;
pub(crate) const SCUPPER_IN: f64 = 3.0;

/// From where her waterline breadth is this, up to this over it.
pub(crate) const DRAFT_BREADTH: f64 = 0.4;
pub(crate) const DRAFT_ABOVE: f64 = 1.6;
/// The most her side leans out by the after marks, a metre up.
const DRAFT_LEAN: f64 = 0.7;

#[derive(Clone, Debug, PartialEq)]
pub struct ShipLivery {
    pub scheme: Scheme,
    /// Her boot line's height in her own space, which the heights here are over.
    pub boot: f32,
    pub bands: Vec<Band>,
    pub ports: Vec<PortRow>,
    pub port_radius: f32,
    pub port_rim: f32,
    /// Along her, over her boot line, radius.
    pub hawse: Option<[f32; 3]>,
    pub scuppers: Option<Scuppers>,
    pub bow: Option<Lettered>,
    pub stern: Option<Lettered>,
    pub port_of: Option<Lettered>,
    pub draft: Option<Draft>,
}

impl ShipLivery {
    /// A whole ship's layout: her pieces wear hers.
    pub fn of(layout: &ShipLayout) -> ShipLivery {
        let scheme = scheme(&layout.resource_name);
        let mut livery = ShipLivery {
            scheme,
            boot: 0.0,
            bands: Vec::new(),
            ports: Vec::new(),
            port_radius: PORT_RADIUS,
            port_rim: PORT_RIM,
            hawse: None,
            scuppers: None,
            bow: None,
            stern: None,
            port_of: None,
            draft: None,
        };
        let Some(structure) = layout.structure.as_deref() else {
            return livery;
        };
        if structure.sections.len() <= 1 {
            return livery;
        }
        let shape = HullShape::of(layout);
        let waterline = structure.waterline_y;
        let boot = waterline + BOOT_ABOVE;
        livery.boot = boot as f32;
        let v = |y: f64| (y - boot) as f32;
        let black = black_top(layout);

        // In order: the sheer line lies over both.
        if let Some((colour, up)) = scheme.boot_top {
            livery.bands.push(Band {
                from: 0.0,
                to: up,
                colour,
            });
        }
        if let Some((colour, over)) = scheme.upper {
            livery.bands.push(Band {
                from: v(waterline + over as f64),
                to: f32::INFINITY,
                colour,
            });
        }
        if let Some((colour, wide, under)) = scheme.sheer_line {
            let to = v(black) - under;
            livery.bands.push(Band {
                from: to - wide,
                to,
                colour,
            });
        }

        livery.ports = port_rows(layout, &shape, boot);
        let gear = HullGear::of(layout, Some(&shape));
        let anchor = gear.as_ref().and_then(HullGear::anchor);
        livery.hawse = gear
            .and_then(|gear| gear.hawse())
            .map(|(x, y, r)| [x as f32, v(y), r as f32]);
        let (aft, fore) = (shape.stations[0], shape.stations[shape.stations.len() - 1]);
        livery.scuppers = Some(Scuppers {
            v: v(black - SCUPPER_DOWN),
            from: shape.paint_u(aft + SCUPPER_IN) as f32,
            to: (fore - SCUPPER_IN) as f32,
            pitch: SCUPPER_PITCH,
        });

        let length = fore - aft;
        let cap = (NAME_PER_LENGTH * length).clamp(NAME_LEAST, NAME_MOST);
        let looks = crate::ship_looks::of(&layout.resource_name);
        let painted = looks.cut_letters.is_none();
        if painted && !scheme.bow.is_empty() {
            livery.bow = bow_name(&shape, scheme.bow, cap, waterline, anchor);
        }
        if painted && !scheme.stern.is_empty() && !shape.torn_aft {
            let (stern, port_of) = stern_names(&shape, &scheme, cap, waterline, boot);
            livery.stern = stern;
            livery.port_of = port_of;
        }
        livery.draft = draft(&shape, structure.keel_y, waterline, boot);
        livery
    }
}

/// As livery.wgsl letters the block font.
pub fn lettered_width(words: &str, height: f64) -> f64 {
    (words.chars().count() as f64 * 6.0 - 1.0).max(0.0) * height / 7.0
}

/// How high her black runs at `x`: to her white line's gilt, else to `black_top`.
pub fn black_at(layout: &ShipLayout, x: f64) -> f64 {
    let line = scheme(&layout.resource_name).white_line;
    match (line, layout.structure.as_deref()) {
        (Some(line), Some(structure)) => structure.waterline_y + line.over_water(x) - line.gilt,
        _ => black_top(layout),
    }
}

/// Its lowest under a white line, else her `white_above`, else her longest section top.
pub fn black_top(layout: &ShipLayout) -> f64 {
    if let Some(line) = scheme(&layout.resource_name).white_line {
        return black_at(layout, line.low[0]);
    }
    if layout.white_above.is_finite() {
        return layout.white_above;
    }
    let Some(structure) = layout.structure.as_deref() else {
        return layout.freeboard;
    };
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for section in &structure.sections {
        let top = section
            .outline
            .iter()
            .map(|p| p.y)
            .fold(f64::NEG_INFINITY, f64::max);
        match runs
            .iter_mut()
            .find(|(height, _)| (height - top).abs() < 0.01)
        {
            Some(run) => run.1 += section.length,
            None => runs.push((top, section.length)),
        }
    }
    runs.iter()
        .fold((0.0, f64::NEG_INFINITY), |best, &(height, long)| {
            if long > best.1 + 1e-9 {
                (height, long)
            } else {
                best
            }
        })
        .0
}

/// Under her sheer as drawn, wherever along the name it is lowest.
fn bow_name(
    shape: &HullShape,
    words: &str,
    cap: f64,
    waterline: f64,
    anchor: Option<[[f64; 2]; 2]>,
) -> Option<Lettered> {
    let boot = waterline + BOOT_ABOVE;
    let (aft, fore) = (shape.stations[0], shape.stations[shape.stations.len() - 1]);
    let half = 0.5 * lettered_width(words, cap);
    let foot_at = |at: f64| {
        let tops = [at - half, at, at + half].map(|x| shape.sheer(x));
        let top = tops.into_iter().fold(f64::INFINITY, f64::min);
        top - cap - (NAME_UNDER_SHEER * cap).max(NAME_UNDER_LEAST)
    };
    let mut at = fore - (NAME_FROM_STEM * (fore - aft)).max(half + 1.0);
    let mut foot = foot_at(at);
    // Abaft her anchor where it would hang over her name.
    if let Some([along, up]) = anchor {
        let beside = at + half + cap > along[0] && at - half - cap < along[1];
        if beside && foot < up[1] + 0.5 * cap && foot + cap > up[0] {
            at = along[0] - cap - half;
            foot = foot_at(at);
        }
    }
    (foot > waterline + OVER_WATER).then(|| Lettered {
        words: words.to_owned(),
        at: at as f32,
        foot: (foot - boot) as f32,
        height: cap as f32,
    })
}

/// On her flat stern or round her counter, centred on her sternpost (ADR 0041); as high as fits.
fn stern_names(
    shape: &HullShape,
    scheme: &Scheme,
    cap: f64,
    waterline: f64,
    boot: f64,
) -> (Option<Lettered>, Option<Lettered>) {
    let line = &shape.lines[0][0];
    let top = line.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let half = |y: f64| HullShape::at(line, y, 1.0);
    let round = shape.stern_u();
    let at = round.map_or(TRANSOM_U, |u| u as f32);
    let fits = |words: &str, height: f64, foot: f64| {
        let need = 0.5 * lettered_width(words, height) + TRANSOM_CLEAR;
        let room = if round.is_some() {
            foot > line[0].y + TRANSOM_CLEAR && shape.round_reach() >= need
        } else {
            half(foot) >= need && half(foot + height) >= need
        };
        foot > waterline + OVER_WATER && room
    };
    let mut height = cap;
    let least = cap * 0.66;
    while height >= least {
        let under_sheer = top - height - (NAME_UNDER_SHEER * height).max(NAME_UNDER_LEAST);
        // On a stern as low as a tug's, midway up it: clear of her boot-top.
        let foot = under_sheer.max(0.5 * (boot + top - height));
        if fits(scheme.stern, height, foot) {
            let name = Lettered {
                words: scheme.stern.to_owned(),
                at,
                foot: (foot - boot) as f32,
                height: height as f32,
            };
            let port_high = height * PORT_LINE as f64;
            let port_foot = foot - PORT_LINE_UNDER as f64 * height;
            let port = (!scheme.port_of.is_empty() && fits(scheme.port_of, port_high, port_foot))
                .then(|| Lettered {
                    words: scheme.port_of.to_owned(),
                    at,
                    foot: (port_foot - boot) as f32,
                    height: port_high as f32,
                });
            return (Some(name), port);
        }
        height -= 0.02;
    }
    (None, None)
}

/// livery.wgsl's: her port's capitals and their foot under her name, in the name's height.
pub(crate) const PORT_LINE: f32 = 0.6;
pub(crate) const PORT_LINE_UNDER: f32 = 1.1;

fn draft(shape: &HullShape, keel: f64, waterline: f64, boot: f64) -> Option<Draft> {
    let broad = |x: f64| {
        let b = shape.breadth(x, waterline, 1);
        !b.is_nan() && b >= DRAFT_BREADTH
    };
    let fore = shape.stations.iter().rev().copied().find(|&x| broad(x))?;
    // Where her side stands up: under her counter each mark would be drawn out into a smear.
    let upright = |x: f64| {
        let high = (waterline + DRAFT_ABOVE).min(shape.sheer(x) - 0.01);
        let [low, high] = [waterline, high].map(|y| shape.breadth(x, y, 1));
        broad(x) && high - low < DRAFT_LEAN * DRAFT_ABOVE
    };
    let mut aft = shape.stations.iter().copied();
    let aft = aft.find(|&x| upright(x))?;
    (fore > aft).then_some(Draft {
        fore: fore as f32,
        aft: shape.paint_u(aft) as f32,
        keel: (keel - boot) as f32,
        top: (waterline + DRAFT_ABOVE - boot) as f32,
    })
}

fn lived_in(kind: RoomKind) -> bool {
    matches!(
        kind,
        RoomKind::Steerage
            | RoomKind::Saloon
            | RoomKind::Cabin
            | RoomKind::Dining
            | RoomKind::Public
            | RoomKind::Service
            | RoomKind::Berths
            | RoomKind::Bath
            | RoomKind::FirstCorridor
            | RoomKind::Helm
    )
}

/// Her data's and her builders' ports (drawn only far: models stand near), else rows by her rooms.
fn port_rows(layout: &ShipLayout, shape: &HullShape, boot: f64) -> Vec<PortRow> {
    let structure = layout.structure.as_deref().expect("a structure");
    let clear =
        |x: f64, y: f64| y >= boot + PORT_CLEAR && y <= black_at(layout, x) - PORT_CLEAR + 1e-9;
    let told = structure
        .openings
        .iter()
        .filter(|opening| {
            opening.kind == OpeningKind::Porthole
                && opening.facing() == 2
                && opening.joins.iter().any(|j| j == ShipOpening::SEA)
        })
        .flat_map(|opening| crate::house_trim::ports(layout, opening));
    let traced = crate::traced_lights::others(layout)
        .into_iter()
        .filter(|light| light.kind == OpeningKind::Porthole);
    // Each one's (u, v), port side then starboard.
    let mut sides: [Vec<[f32; 2]>; 2] = [Vec::new(), Vec::new()];
    for port in told.chain(traced) {
        let (x, y) = (port.centre.x, port.centre.y);
        if clear(x, y) {
            let way = if port.centre.z > 0.0 { 1 } else { -1 };
            let v = hull_drawing::paint_v(shape, x, y, way, boot);
            sides[usize::from(way > 0)].push([shape.paint_u(x) as f32, v as f32]);
        }
    }
    let mut rows = if sides.iter().any(|side| !side.is_empty()) {
        let [port, starboard] = sides;
        let faced = |port: &[f32; 2], across: &[[f32; 2]]| {
            across.iter().any(|other| {
                (port[0] - other[0]).abs() < SAME_PLACE && (port[1] - other[1]).abs() < SAME_PLACE
            })
        };
        // One place for the two of a pair: her sides are the same but for a few.
        let (both, starboard_only) = starboard.iter().partition(|p| faced(p, &port));
        let port_only: Vec<[f32; 2]> = port
            .iter()
            .copied()
            .filter(|p| !faced(p, &starboard))
            .collect();
        [(both, 0), (starboard_only, 1), (port_only, -1)]
            .into_iter()
            .flat_map(|(ports, side)| {
                rows_of(ports).into_iter().map(move |ports| PortRow {
                    ports,
                    near: false,
                    side,
                })
            })
            .collect()
    } else {
        rooms_rows(layout, shape, boot, &|y| clear(0.0, y))
    };
    rows.sort_by(|a, b| {
        b.ports
            .len()
            .cmp(&a.ports.len())
            .then(a.ports[0][0].total_cmp(&b.ports[0][0]))
            .then(a.ports[0][1].total_cmp(&b.ports[0][1]))
    });
    rows.truncate(ROWS);
    let mut room = PLACES;
    rows.retain(|row| {
        let fits = row.ports.len() <= room;
        room -= if fits { row.ports.len() } else { 0 };
        fits
    });
    // As livery.wgsl walks them: up her side by each row's lowest.
    rows.sort_by(|a, b| {
        a.span()[0]
            .total_cmp(&b.span()[0])
            .then(a.ports[0][0].total_cmp(&b.ports[0][0]))
    });
    rows
}

/// Metres on her paint: her two sides' ports this near each other's places are one row.
const SAME_PLACE: f32 = 1e-3;

/// Aft to fore, each port on the row whose last stands nearest its height; none twice.
fn rows_of(mut ports: Vec<[f32; 2]>) -> Vec<Vec<[f32; 2]>> {
    ports.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let apart = 2.0 * PORT_RADIUS;
    let mut rows: Vec<Vec<[f32; 2]>> = Vec::new();
    for port in ports {
        let off = |row: &Vec<[f32; 2]>| {
            let last = row[row.len() - 1];
            [port[0] - last[0], (port[1] - last[1]).abs()]
        };
        if rows
            .iter()
            .any(|row| off(row)[0] < apart && off(row)[1] < apart)
        {
            continue;
        }
        let nearest = rows
            .iter_mut()
            .filter(|row| off(row)[1] < ROW_CLIMB)
            .min_by(|a, b| off(a)[1].total_cmp(&off(b)[1]));
        match nearest {
            Some(row) => row.push(port),
            None => rows.push(vec![port]),
        }
    }
    rows
}

fn rooms_rows(
    layout: &ShipLayout,
    shape: &HullShape,
    boot: f64,
    clear: &dyn Fn(f64) -> bool,
) -> Vec<PortRow> {
    // Height, first port's middle, last's furthest.
    let mut rows: Vec<(f64, f64, f64)> = Vec::new();
    let kinds = crate::room_kinds::of(layout, None);
    for (room, kind) in layout.rooms.iter().zip(kinds) {
        if !lived_in(kind) {
            continue;
        }
        let y = room.floor_height + PORT_UP;
        let x = room.area.position.x + room.area.size.x * 0.5;
        let starboard = shape.breadth(x, y, 1);
        let port = shape.breadth(x, y, -1);
        let reaches = (!starboard.is_nan() && room.area.end().y >= starboard - SIDE_REACH)
            || (!port.is_nan() && -room.area.position.y >= port - SIDE_REACH);
        let (from, to) = (room.area.position.x, room.area.end().x);
        if !reaches || to - from < PORT_PITCH as f64 || !clear(y) {
            continue;
        }
        let (from, to) = (from + 0.5 * PORT_PITCH as f64, to - 0.5 * PORT_PITCH as f64);
        match rows.iter_mut().find(|r| (r.0 - y).abs() < ROW_MERGE) {
            Some(r) => {
                r.1 = r.1.min(from);
                r.2 = r.2.max(to);
            }
            None => rows.push((y, from, to)),
        }
    }
    rows.into_iter()
        .map(|(y, from, to)| {
            let count = ((to - from) / PORT_PITCH as f64 + 1e-3).floor() as usize + 1;
            PortRow {
                ports: (0..count)
                    .map(|i| {
                        let u = from as f32 + i as f32 * PORT_PITCH;
                        let v = hull_drawing::paint_v(shape, u as f64, y, 1, boot);
                        [u, v as f32]
                    })
                    .collect(),
                near: true,
                side: 0,
            }
        })
        .collect()
}
