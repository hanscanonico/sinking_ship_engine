//! What she wears from outside (ADR 0038), worked out from her data once she is dressed: her
//! type's scheme of paint (a White Star liner's black, gold line and buff funnels; a tug's red
//! funnel; a barque's copper bottom), and where on her shell her livery lays its bands, rows of
//! ports, name, draft marks and the rust run down from her hawse and scuppers. Heights are on
//! her shell's paint as `hull_drawing` lays it out: `v` metres up her girth over her boot line
//! (on her upright sides and her counter, her height over it), `u` metres along her (round her
//! stern where it rounds in, as far round it: `HullShape::paint_u`); her flat stern's `u` from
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

/// A run of ports, or a row of scuppers, along her: their middles `v` up, `pitch` apart, the
/// first half a pitch on from `from`, the last no further than `to`. `near`: drawn at every
/// distance, where no model stands in for them near. `side`: on her starboard side only (1),
/// her port side only (-1), or on both (0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub v: f32,
    pub from: f32,
    pub to: f32,
    pub pitch: f32,
    pub near: bool,
    pub side: i32,
}

impl Row {
    /// The middles of its ports along her, as Shoal counts them (`PortRow`).
    pub fn middles(&self) -> Vec<f32> {
        let first = self.from + 0.5 * self.pitch;
        let count = ((self.to - first) / self.pitch + 1e-3).floor() as i32 + 1;
        (0..count.max(0))
            .map(|i| first + i as f32 * self.pitch)
            .collect()
    }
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
pub(crate) const LETTER_WHITE: Srgb = [0.92, 0.91, 0.86];
/// Red funnels: a coaster's and a tug's.
pub const FUNNEL_RED: Srgb = [0.62, 0.15, 0.08];
/// A funnel's black top, a black funnel.
pub(crate) const FUNNEL_BLACK: Srgb = [0.12, 0.12, 0.12];
/// A tramp's company colour.
pub(crate) const FUNNEL_BROWN: Srgb = [0.42, 0.2, 0.1];
/// Copper sheathing gone dull, on a sailing ship's bottom.
pub const COPPER: Srgb = [0.56, 0.37, 0.23];
/// A ferry's dark blue hull.
pub(crate) const NAVY: Srgb = [0.07, 0.1, 0.2];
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
pub(crate) const NAME_PER_LENGTH: f64 = 0.0017;
pub(crate) const NAME_LEAST: f64 = 0.28;
pub(crate) const NAME_MOST: f64 = 0.46;
/// How far aft of her stem her name's middle stands, in her length.
pub(crate) const NAME_FROM_STEM: f64 = 0.045;
/// How far under her sheer her name's capitals' top stands, in their height, and at least.
pub(crate) const NAME_UNDER_SHEER: f64 = 2.0;
pub(crate) const NAME_UNDER_LEAST: f64 = 0.35;
/// How far clear of her flat stern's edges her stern name keeps.
pub(crate) const TRANSOM_CLEAR: f64 = 0.3;
/// Lettering this near her waterline is not drawn.
pub(crate) const OVER_WATER: f64 = 0.5;

/// A port of the kit's: its glass and its rim, so the rows drawn far match the models near.
pub(crate) const PORT_RADIUS: f32 = 0.2;
pub(crate) const PORT_RIM: f32 = 0.045;
/// Rows of ports drawn where she has rooms behind her side but no portholes of her data:
/// their middles over the room's floor, how far apart, and how near her side a room must
/// come (her breadth there less this) to have them.
pub(crate) const PORT_UP: f64 = 1.35;
pub(crate) const PORT_PITCH: f32 = 2.2;
pub(crate) const SIDE_REACH: f64 = 1.2;
/// A row of ports this near her boot line, or her black's top, is not drawn.
pub const PORT_CLEAR: f64 = 0.6;
/// Two rows of ports worked out from her rooms this near in height are one.
pub(crate) const ROW_MERGE: f64 = 0.3;
/// How many runs of ports her livery holds (Shoal's PORT_ROWS).
pub const ROWS: usize = 40;
/// A port of her data this near where its run's pitch puts the next is the next of that run.
pub(crate) const RUN_SNAP: f64 = 0.002;

/// Her scuppers: how far under her black's top, how far apart, and how far in from her ends.
pub(crate) const SCUPPER_DOWN: f64 = 0.12;
pub(crate) const SCUPPER_PITCH: f32 = 4.5;
pub(crate) const SCUPPER_IN: f64 = 3.0;

/// Draft marks: from where her breadth at her waterline is this, up to this over it.
pub(crate) const DRAFT_BREADTH: f64 = 0.4;
pub(crate) const DRAFT_ABOVE: f64 = 1.6;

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
            from: shape.paint_u(aft + SCUPPER_IN) as f32,
            to: (fore - SCUPPER_IN) as f32,
            pitch: SCUPPER_PITCH,
            near: true,
            side: 0,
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

/// Her name across her stern and her port under it, as high as fits it: across her flat stern
/// (TRANSOM_U), or round her counter where it rounds in to her centreline, centred on her
/// sternpost (`HullShape::stern_u`) and no further round it either side than its round runs,
/// over its underside there (ADR 0041). None where her flat stern rounds in too narrow for it.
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
    // From a liner's height down to two-thirds of it, the first that fits.
    let mut height = cap;
    let least = cap * 0.66;
    while height >= least {
        let foot = top - height - (NAME_UNDER_SHEER * height).max(NAME_UNDER_LEAST);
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

/// Shoal's PORT_LINE and PORT_LINE_UNDER (livery.wgsl's): her port's capitals as a share of her
/// stern name's height, their foot under the name's in its height.
pub(crate) const PORT_LINE: f32 = 0.6;
pub(crate) const PORT_LINE_UNDER: f32 = 1.1;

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
        aft: shape.paint_u(aft) as f32,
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

/// Her ports on her black, as runs of evenly spaced ones: where her data has portholes in her
/// side, each of their ports exactly where the kit's model of it stands (`house_trim::ports`),
/// drawn only far off (the models stand in for them near), a run that matches on both her sides
/// laid once for both; else a run along each height her lived-in rooms come to her side at,
/// PORT_PITCH apart, drawn at every distance. Clear of her boot line and her black's top; the
/// longest ROWS of them, in order up her and along her.
fn port_rows(layout: &ShipLayout, shape: &HullShape, boot: f64, black: f64) -> Vec<Row> {
    let structure = layout.structure.as_deref().expect("a structure");
    let clear = |y: f64| y >= boot + PORT_CLEAR && y <= black - PORT_CLEAR;
    // Her data's ports, port side's and starboard's: (height, along her).
    let mut sides: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    for opening in &structure.openings {
        if opening.kind != OpeningKind::Porthole
            || opening.facing() != 2
            || !opening.joins.iter().any(|j| j == ShipOpening::SEA)
            || !clear(opening.centre.y)
        {
            continue;
        }
        // Along her paint: round her stern where it rounds in, as her shell is laid out.
        let side = usize::from(opening.centre.z > 0.0);
        for port in crate::house_trim::ports(opening) {
            sides[side].push((opening.centre.y, shape.paint_u(port.centre.x)));
        }
    }
    let mut rows = if sides.iter().any(|s| !s.is_empty()) {
        let [port, starboard] = sides.map(runs_of);
        let same = |a: &Run, b: &Run| {
            (a.0 - b.0).abs() < SAME_RUN
                && (a.1 - b.1).abs() < SAME_RUN
                && (a.2 - b.2).abs() < SAME_RUN
                && a.3 == b.3
        };
        let mut rows = Vec::with_capacity(port.len() + starboard.len());
        for run in &starboard {
            let both = port.iter().any(|p| same(p, run));
            rows.push(run_row(run, boot, if both { 0 } else { 1 }));
        }
        for run in &port {
            if !starboard.iter().any(|s| same(s, run)) {
                rows.push(run_row(run, boot, -1));
            }
        }
        rows
    } else {
        rooms_rows(layout, shape, boot, &clear)
    };
    rows.sort_by(|a, b| {
        (b.to - b.from)
            .total_cmp(&(a.to - a.from))
            .then(a.v.total_cmp(&b.v))
            .then(a.from.total_cmp(&b.from))
    });
    rows.truncate(ROWS);
    rows.sort_by(|a, b| a.v.total_cmp(&b.v).then(a.from.total_cmp(&b.from)));
    rows
}

/// A run of her data's ports: its height, its first's middle along her, its pitch, how many.
type Run = (f64, f64, f64, usize);

/// Two runs whose every number is this close are one.
const SAME_RUN: f64 = 1e-4;

/// A run of her data's ports as her livery holds it, its height over her boot line.
fn run_row(run: &Run, boot: f64, side: i32) -> Row {
    let &(y, first, pitch, count) = run;
    Row {
        v: (y - boot) as f32,
        from: (first - 0.5 * pitch) as f32,
        to: (first + (count - 1) as f64 * pitch) as f32,
        pitch: pitch as f32,
        near: false,
        side,
    }
}

/// A side's ports (height, along her) as runs of evenly spaced ones at a height, each port in
/// one: a run takes the next port along where its pitch puts it (within RUN_SNAP), a lone port
/// takes the next as its second, setting its pitch; a port standing on another's place is that
/// one. A lone port's pitch is PORT_PITCH.
fn runs_of(mut ports: Vec<(f64, f64)>) -> Vec<Run> {
    ports.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let apart = 2.0 * PORT_RADIUS as f64;
    let mut runs: Vec<Run> = Vec::new();
    for (y, x) in ports {
        if let Some(run) = runs.last_mut().filter(|run| (run.0 - y).abs() < SAME_RUN) {
            let last = run.1 + (run.3 - 1) as f64 * run.2;
            if x - last < apart {
                continue;
            }
            if run.3 == 1 {
                (run.2, run.3) = (x - run.1, 2);
                continue;
            }
            if (x - last - run.2).abs() < RUN_SNAP {
                run.3 += 1;
                continue;
            }
        }
        runs.push((y, x, PORT_PITCH as f64, 1));
    }
    runs
}

/// Rows of ports where she has no portholes of her data: one along each height her lived-in
/// rooms come to her side at, PORT_PITCH apart from end to end of the rooms there.
fn rooms_rows(
    layout: &ShipLayout,
    shape: &HullShape,
    boot: f64,
    clear: &dyn Fn(f64) -> bool,
) -> Vec<Row> {
    // Each row: its height, its first port's middle and its last's furthest.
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
        .map(|(y, from, to)| Row {
            v: (y - boot) as f32,
            from: (from - 0.5 * PORT_PITCH as f64) as f32,
            to: to as f32,
            pitch: PORT_PITCH,
            near: true,
            side: 0,
        })
        .collect()
}
