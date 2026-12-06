//! What she wears from outside (ADR 0038), worked out from her data once she is dressed: her
//! type's scheme of paint (a White Star liner's black, gold line and buff funnels; a tug's red
//! funnel; a barque's copper bottom), and where on her shell her livery lays its bands, rows of
//! ports, name, draft marks and the rust run down from her hawse and scuppers. Heights are on
//! her shell's paint as `hull_drawing` lays it out: `v` metres up her girth over her boot line
//! (on her upright sides, her height over it), `u` metres along her; her flat stern's `u` from
//! `TRANSOM_U`. The client turns it into Shoal's `Livery` on her shell's materials, and her
//! paints' tints (`paints`). Drawing only: nothing here is read by the match.

use crate::hull_drawing::{BOOT_ABOVE, TRANSOM_U};
use crate::hull_gear::HullGear;
use crate::hull_shape::HullShape;
use crate::room_kind::RoomKind;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};

/// A colour as sRGB, 0..1.
pub type Srgb = [f32; 3];

/// Paint by height: a band from `from` to `to` up her shell's `v`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub from: f32,
    pub to: f32,
    pub colour: Srgb,
}

/// A row of ports, or of scuppers, along her: their middles `v` up, from `from` to `to` along
/// her, `pitch` apart. `near`: drawn at every distance, where no model stands in for them near.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub v: f32,
    pub from: f32,
    pub to: f32,
    pub pitch: f32,
    pub near: bool,
}

/// A line of lettering on her: its words, its middle along her, its capitals' foot up her and
/// their height.
#[derive(Clone, Debug, PartialEq)]
pub struct Lettered {
    pub words: String,
    pub at: f32,
    pub foot: f32,
    pub height: f32,
}

/// Her draft marks: a Roman numeral a foot apart up from her keel, at `fore` and `aft` along her,
/// up to `top`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    pub fore: f32,
    pub aft: f32,
    pub keel: f32,
    pub top: f32,
}

/// A ship type's paint and wear: tints over Unity's paints where they differ (None keeps it),
/// her lines of paint, how worn she is, and her name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scheme {
    pub hull: Option<Srgb>,
    pub bottom: Option<Srgb>,
    pub house: Option<Srgb>,
    pub funnel: Option<Srgb>,
    pub funnel_top: Option<Srgb>,
    /// Her sheer line: its colour, how wide, and how far its top stands under her black's top.
    pub sheer_line: Option<(Srgb, f32, f32)>,
    /// A band of another paint from her boot line up so far (a boot-topping).
    pub boot_top: Option<(Srgb, f32)>,
    /// Her upper strake's paint from so high over her waterline up.
    pub upper: Option<(Srgb, f32)>,
    /// 0 new paint, 1 a working ship's, 2 rust-streaked.
    pub age: f32,
    /// Her name on her bow, on her stern and her port of registry under it.
    pub bow: &'static str,
    pub stern: &'static str,
    pub port_of: &'static str,
    pub lettering: Srgb,
}

/// Black topsides' paint.
pub const BLACK: Srgb = [0.19, 0.19, 0.2];
/// White and cream as her houses' paint has them (SceneAuthoring's PaintWhite).
pub const WHITE: Srgb = [1.0, 0.99, 0.95];
/// Gold-leaf yellow: a White Star liner's sheer line and name.
pub const GOLD: Srgb = [0.86, 0.66, 0.24];
/// A name's and a sheer line's white.
pub const LETTER_WHITE: Srgb = [0.92, 0.91, 0.86];
/// Red funnels: a coaster's and a tug's.
pub const FUNNEL_RED: Srgb = [0.62, 0.15, 0.08];
/// A funnel's black top, a black funnel.
pub const FUNNEL_BLACK: Srgb = [0.12, 0.12, 0.12];
/// A tramp's company colour.
pub const FUNNEL_BROWN: Srgb = [0.42, 0.2, 0.1];
/// Copper sheathing gone dull, on a sailing ship's bottom.
pub const COPPER: Srgb = [0.56, 0.37, 0.23];
/// A ferry's dark blue hull.
pub const NAVY: Srgb = [0.07, 0.1, 0.2];
/// A draft mark's white.
pub const DRAFT_WHITE: Srgb = [0.9, 0.9, 0.86];

/// A scheme with nothing over Unity's paints, of this age.
const fn plain(age: f32) -> Scheme {
    Scheme {
        hull: None,
        bottom: None,
        house: None,
        funnel: None,
        funnel_top: None,
        sheer_line: None,
        boot_top: None,
        upper: None,
        age,
        bow: "",
        stern: "",
        port_of: "",
        lettering: LETTER_WHITE,
    }
}

/// Each type's scheme, by her data's name: a liner new from her builders, the rest working
/// ships of some years, the tug and the trawler the most worn.
pub fn scheme(name: &str) -> Scheme {
    match name {
        "titanic" | "small_titanic" => Scheme {
            sheer_line: Some((GOLD, 0.12, 0.22)),
            bow: "TITANIC",
            stern: "TITANIC",
            port_of: "LIVERPOOL",
            lettering: GOLD,
            ..plain(0.25)
        },
        "steamer" => Scheme {
            funnel: Some(FUNNEL_RED),
            funnel_top: Some(FUNNEL_BLACK),
            sheer_line: Some((LETTER_WHITE, 0.08, 0.18)),
            bow: "GLENCOE",
            stern: "GLENCOE",
            port_of: "GLASGOW",
            ..plain(0.7)
        },
        "tug" => Scheme {
            funnel: Some(FUNNEL_RED),
            funnel_top: Some(FUNNEL_BLACK),
            sheer_line: Some((LETTER_WHITE, 0.08, 0.15)),
            bow: "VIGILANT",
            stern: "VIGILANT",
            port_of: "LIVERPOOL",
            ..plain(1.3)
        },
        "trawler" => Scheme {
            funnel: Some(FUNNEL_BLACK),
            funnel_top: Some(FUNNEL_BLACK),
            bow: "GY 207",
            stern: "NORTHERN GEM",
            port_of: "GRIMSBY",
            ..plain(1.7)
        },
        "freighter" => Scheme {
            funnel: Some(FUNNEL_BROWN),
            funnel_top: Some(FUNNEL_BLACK),
            sheer_line: Some((LETTER_WHITE, 0.1, 0.2)),
            boot_top: Some(([0.36, 0.09, 0.06], 0.45)),
            bow: "ARDMORE",
            stern: "ARDMORE",
            port_of: "CARDIFF",
            ..plain(1.1)
        },
        "ferry" => Scheme {
            hull: Some(NAVY),
            upper: Some((WHITE, 2.4)),
            bow: "PRINCESS MAY",
            stern: "PRINCESS MAY",
            port_of: "STRANRAER",
            ..plain(0.6)
        },
        "barque" => Scheme {
            bottom: Some(COPPER),
            sheer_line: Some((WHITE, 0.5, 0.45)),
            bow: "LOCH LINNHE",
            stern: "LOCH LINNHE",
            port_of: "GLASGOW",
            lettering: GOLD,
            ..plain(0.9)
        },
        _ => plain(0.8),
    }
}

/// How high a liner's name stands for her length (a Titanic's 0.46 m), and the least and most.
pub const NAME_PER_LENGTH: f64 = 0.0017;
pub const NAME_LEAST: f64 = 0.28;
pub const NAME_MOST: f64 = 0.46;
/// How far aft of her stem her name's middle stands, in her length.
pub const NAME_FROM_STEM: f64 = 0.045;
/// How far under her sheer her name's capitals' top stands, in their height, and at least.
pub const NAME_UNDER_SHEER: f64 = 2.0;
pub const NAME_UNDER_LEAST: f64 = 0.35;
/// How far clear of her flat stern's edges her stern name keeps.
pub const TRANSOM_CLEAR: f64 = 0.3;
/// Lettering this near her waterline is not drawn.
pub const OVER_WATER: f64 = 0.5;

/// A port of the kit's: its glass and its rim, so the rows drawn far match the models near.
pub const PORT_RADIUS: f32 = 0.2;
pub const PORT_RIM: f32 = 0.045;
/// Rows of ports drawn where she has rooms behind her side but no portholes of her data:
/// their middles over the room's floor, how far apart, and how near her side a room must
/// come (her breadth there less this) to have them.
pub const PORT_UP: f64 = 1.35;
pub const PORT_PITCH: f32 = 2.2;
pub const SIDE_REACH: f64 = 1.2;
/// A row of ports this near her boot line, or her black's top, is not drawn.
pub const PORT_CLEAR: f64 = 0.6;
/// Two rows of ports this near in height are one.
pub const ROW_MERGE: f64 = 0.3;
/// How many rows of ports her livery holds (Shoal's PORT_ROWS).
pub const ROWS: usize = 6;

/// Her scuppers: how far under her black's top, how far apart, and how far in from her ends.
pub const SCUPPER_DOWN: f64 = 0.12;
pub const SCUPPER_PITCH: f32 = 4.5;
pub const SCUPPER_IN: f64 = 3.0;

/// Draft marks: from where her breadth at her waterline is this, up to this over it.
pub const DRAFT_BREADTH: f64 = 0.4;
pub const DRAFT_ABOVE: f64 = 1.6;

/// What she wears from outside.
#[derive(Clone, Debug, PartialEq)]
pub struct ShipLivery {
    pub scheme: Scheme,
    /// Her bands over her shell, in order.
    pub bands: Vec<Band>,
    pub ports: Vec<Row>,
    pub port_radius: f32,
    pub port_rim: f32,
    /// Her hawse: along her, up her shell, its radius.
    pub hawse: Option<[f32; 3]>,
    pub scuppers: Option<Row>,
    pub bow: Option<Lettered>,
    pub stern: Option<Lettered>,
    pub port_of: Option<Lettered>,
    pub draft: Option<Draft>,
}

impl ShipLivery {
    /// Her livery, from her layout (a whole ship's: her pieces wear hers).
    pub fn of(layout: &ShipLayout) -> ShipLivery {
        let scheme = scheme(&layout.resource_name);
        let mut livery = ShipLivery {
            scheme,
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
        let v = |y: f64| (y - boot) as f32;
        let black = black_top(layout);

        // Her bands, laid in order: boot-topping, upper strake, sheer line over both.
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

        livery.ports = port_rows(layout, &shape, boot, black);
        livery.hawse = HullGear::of(layout, Some(&shape))
            .and_then(|gear| gear.hawse())
            .map(|(x, y, r)| [x as f32, v(y), r as f32]);
        let (aft, fore) = (shape.stations[0], shape.stations[shape.stations.len() - 1]);
        livery.scuppers = Some(Row {
            v: v(black - SCUPPER_DOWN),
            from: (aft + SCUPPER_IN) as f32,
            to: (fore - SCUPPER_IN) as f32,
            pitch: SCUPPER_PITCH,
            near: true,
        });

        let length = fore - aft;
        let cap = (NAME_PER_LENGTH * length).clamp(NAME_LEAST, NAME_MOST);
        if !scheme.bow.is_empty() {
            livery.bow = bow_name(layout, scheme.bow, cap, fore, length, waterline, boot);
        }
        if !scheme.stern.is_empty() && !shape.torn_aft {
            let (stern, port_of) = stern_names(&shape, &scheme, cap, waterline, boot);
            livery.stern = stern;
            livery.port_of = port_of;
        }
        livery.draft = draft(&shape, structure.keel_y, waterline, boot);
        livery
    }
}

/// How wide a line of the block font is lettered (Shoal's `Letters::width`).
pub fn lettered_width(words: &str, height: f64) -> f64 {
    (words.chars().count() as f64 * 6.0 - 1.0).max(0.0) * height / 7.0
}

/// The top of her black: her `white_above` where she has one, else her main sheer — the
/// height her sections' tops stand at over most of her length.
pub fn black_top(layout: &ShipLayout) -> f64 {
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

/// The top of her section's line at a place along her.
fn top_at(layout: &ShipLayout, x: f64) -> Option<f64> {
    let structure = layout.structure.as_deref()?;
    let section = structure
        .sections
        .iter()
        .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))?;
    Some(
        section
            .outline
            .iter()
            .map(|p| p.y)
            .fold(f64::NEG_INFINITY, f64::max),
    )
}

/// Her name on her bow, either side.
fn bow_name(
    layout: &ShipLayout,
    words: &str,
    cap: f64,
    fore: f64,
    length: f64,
    waterline: f64,
    boot: f64,
) -> Option<Lettered> {
    let wide = lettered_width(words, cap);
    let at = fore - (NAME_FROM_STEM * length).max(0.5 * wide + 1.0);
    let top = top_at(layout, at)?;
    let foot = top - cap - (NAME_UNDER_SHEER * cap).max(NAME_UNDER_LEAST);
    (foot > waterline + OVER_WATER).then(|| Lettered {
        words: words.to_owned(),
        at: at as f32,
        foot: (foot - boot) as f32,
        height: cap as f32,
    })
}

/// Her name across her flat stern and her port under it, as high as fits it (none where her
/// stern rounds in too narrow for it, or is no flat stern at all).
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
    let fits = |words: &str, height: f64, foot: f64| {
        let need = 0.5 * lettered_width(words, height) + TRANSOM_CLEAR;
        foot > waterline + OVER_WATER && half(foot) >= need && half(foot + height) >= need
    };
    // From a liner's height down to two-thirds of it, the first that fits.
    let mut height = cap;
    let least = cap * 0.66;
    while height >= least {
        let foot = top - height - (NAME_UNDER_SHEER * height).max(NAME_UNDER_LEAST);
        if fits(scheme.stern, height, foot) {
            let name = Lettered {
                words: scheme.stern.to_owned(),
                at: TRANSOM_U,
                foot: (foot - boot) as f32,
                height: height as f32,
            };
            let port_high = height * PORT_LINE as f64;
            let port_foot = foot - PORT_LINE_UNDER as f64 * height;
            let port = (!scheme.port_of.is_empty() && fits(scheme.port_of, port_high, port_foot))
                .then(|| Lettered {
                    words: scheme.port_of.to_owned(),
                    at: TRANSOM_U,
                    foot: (port_foot - boot) as f32,
                    height: port_high as f32,
                });
            return (Some(name), port);
        }
        height -= 0.02;
    }
    (None, None)
}

/// Shoal's PORT_LINE and PORT_LINE_UNDER (livery.wgsl's): her port's capitals as a share of her
/// stern name's height, their foot under the name's in its height.
pub const PORT_LINE: f32 = 0.6;
pub const PORT_LINE_UNDER: f32 = 1.1;

/// Her draft marks, fore and aft where her breadth at her waterline is DRAFT_BREADTH.
fn draft(shape: &HullShape, keel: f64, waterline: f64, boot: f64) -> Option<Draft> {
    let broad = |x: f64| {
        let b = shape.breadth(x, waterline, 1);
        !b.is_nan() && b >= DRAFT_BREADTH
    };
    let fore = shape.stations.iter().rev().copied().find(|&x| broad(x))?;
    let aft = shape.stations.iter().copied().find(|&x| broad(x))?;
    (fore > aft).then_some(Draft {
        fore: fore as f32,
        aft: aft as f32,
        keel: (keel - boot) as f32,
        top: (waterline + DRAFT_ABOVE - boot) as f32,
    })
}

/// Whether a room of a kind has ports in her side: where people live, eat and work.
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

/// Her rows of ports on her black: the rows of her data's portholes in her side where she has
/// them (drawn only far off: the kit's models stand in for them near), else a row along each
/// height her lived-in rooms come to her side at (drawn at every distance); clear of her boot
/// line and her black's top, the longest ROWS of them.
fn port_rows(layout: &ShipLayout, shape: &HullShape, boot: f64, black: f64) -> Vec<Row> {
    let structure = layout.structure.as_deref().expect("a structure");
    // Each row: its height, its extent along her, its ports' middles, whether drawn near.
    let mut rows: Vec<(f64, f64, f64, Vec<f64>, bool)> = Vec::new();
    let mut add = |y: f64, from: f64, to: f64, xs: &[f64], near: bool| {
        if y < boot + PORT_CLEAR || y > black - PORT_CLEAR {
            return;
        }
        match rows.iter_mut().find(|r| (r.0 - y).abs() < ROW_MERGE) {
            Some(r) => {
                r.1 = r.1.min(from);
                r.2 = r.2.max(to);
                r.3.extend_from_slice(xs);
            }
            None => rows.push((y, from, to, xs.to_vec(), near)),
        }
    };
    let data: Vec<&ShipOpening> = structure
        .openings
        .iter()
        .filter(|o| {
            o.kind == OpeningKind::Porthole
                && o.facing() == 2
                && o.joins.iter().any(|j| j == ShipOpening::SEA)
        })
        .collect();
    if !data.is_empty() {
        for opening in data {
            let xs: Vec<f64> = crate::house_trim::ports(opening)
                .iter()
                .map(|p| p.centre.x)
                .collect();
            let from = xs.iter().copied().fold(f64::INFINITY, f64::min);
            let to = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if from <= to {
                add(opening.centre.y, from, to, &xs, false);
            }
        }
    } else {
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
            if reaches && to - from >= PORT_PITCH as f64 {
                add(
                    y,
                    from + 0.5 * PORT_PITCH as f64,
                    to - 0.5 * PORT_PITCH as f64,
                    &[],
                    true,
                );
            }
        }
    }
    rows.sort_by(|a, b| {
        (b.2 - b.1)
            .total_cmp(&(a.2 - a.1))
            .then(a.0.total_cmp(&b.0))
    });
    rows.truncate(ROWS);
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter()
        .map(|(y, from, to, xs, near)| {
            let pitch = pitch_of(xs).unwrap_or(PORT_PITCH as f64);
            Row {
                v: (y - boot) as f32,
                from: (from - 0.5 * pitch) as f32,
                to: to as f32,
                pitch: pitch as f32,
                near,
            }
        })
        .collect()
}

/// How far apart a row's ports stand: the middle of the gaps between neighbours (a row's own
/// gaps, where a run of cabins gives way to a store, are its long ones); None for fewer than two.
fn pitch_of(mut xs: Vec<f64>) -> Option<f64> {
    xs.sort_by(f64::total_cmp);
    let mut gaps: Vec<f64> = xs
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|&gap| gap > PORT_RADIUS as f64 * 2.0)
        .collect();
    gaps.sort_by(f64::total_cmp);
    gaps.get(gaps.len() / 2).copied()
}
