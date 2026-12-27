//! Her grand staircases as the kit draws them, a storey by the half landing it turns on (ADR 0404).

use crate::axes;
use crate::fittings::{Coats, Fittings, Pane};
use crate::her_measures::DECK_THICKNESS;
use crate::paint::Finish;
use crate::part_kit::Kit;
use crate::stair_steps::StairSteps;
use glam::{Mat4, Vec3};
use sim::geometry2d::Geometry2D;
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3 as SimVec3;
use std::collections::HashSet;
use std::ops::Range;

/// tools/models/staircase.py's: the middle flight's run, the landing's depth, metres.
pub const RUN: f64 = 2.8125;
pub const DEEP: f64 = 1.8125;
/// How far on from the first step its foot's newels stand, and how far off her centreline.
pub const FOOT: f64 = 0.6875;
const FAN: f64 = 2.75;
/// About a step's rise, and the radius a fan's fronts and a narrow flight's are bowed to.
const RISER: f64 = 0.175;
const BOWED: [f64; 2] = [8.0, 40.0];

/// How far out of its opening's edge a gallery's balustrade stands, and its pedestals' height.
const PROUD: f64 = 0.02;
const PEDESTAL: f64 = 1.06;
/// The cased beam under a deck's edge, and a column's girth against its model's.
const BEAM: f64 = 0.36;
const GIRTH: f32 = 1.2;
/// Metres of a bow's end a pedestal takes, and the stretches it is parted in.
const CLEAR: f64 = 0.125;
const FIFTHS: usize = 5;

/// Where the middle pier's top is from the first step, and the clock's wall from its landing's end.
const PIER: [f64; 2] = [0.22, 1.36];
const PANELLED: f64 = 0.012;
/// What shuts the space under a lowest storey is drawn this far under its top, inside the stair.
pub const SUNK: f64 = 0.2;

/// Metres before a flight's foot, beside it and behind its wall in which no lamp hangs.
const BEFORE: f64 = 1.6;
const BESIDE: f64 = 0.3;
const BEHIND: f64 = 1.2;

const NEAR: f64 = 0.02;

/// The opening in the deck a storey climbs to.
#[derive(Debug, PartialEq)]
struct Well {
    part: &'static str,
    side: &'static str,
    /// From a square corner in to the fan's newel, where there is room between them.
    corner: Option<&'static str>,
    bow: Option<Bow>,
}

/// How far aft of the first step a bowed opening's middle is, and its shoulders.
#[derive(Debug, PartialEq)]
struct Bow {
    part: &'static str,
    back: f64,
    shoulder: f64,
}

/// What stands on a middle pier: its part, and what burns of it with its light over the pier.
#[derive(Debug, PartialEq)]
struct Lamp {
    part: &'static str,
    burns: Option<(&'static str, [f64; 3])>,
}

const CHERUB: Lamp = Lamp {
    part: "grand_cherub",
    burns: Some(("grand_flame", [-0.052, 0.863, -0.041])),
};
const CANDELABRUM: Lamp = Lamp {
    part: "grand_candelabrum",
    burns: Some(("grand_candles", [0.0, 0.88, 0.0])),
};
const PIER_URN: Lamp = Lamp {
    part: URN,
    burns: None,
};

/// A storey as tools/models/staircase.py's `TYPES` has it, metres.
#[derive(Debug, PartialEq)]
pub struct Kind {
    pub part: &'static str,
    pub rise: f64,
    /// Of that, what its side flights climb.
    pub side: f64,
    /// Where a side flight begins and ends, off her centreline.
    pub inner: f64,
    pub outer: f64,
    /// Its middle flight widens to its foot, a pier before it.
    pub fan: bool,
    lamp: Option<Lamp>,
    skirt: Option<&'static str>,
    well: Well,
    /// The opening's where no storey stands on it.
    last: Option<Well>,
}

const SQUARE: Well = Well {
    part: "grand_well_main",
    side: "grand_bay_side",
    corner: Some("grand_bay_short"),
    bow: None,
};

/// The storey that comes down into the reception room before the dining saloon.
const DINING: &str = "grand_stair_dining";

pub static KINDS: [Kind; 5] = [
    Kind {
        part: "grand_stair_main",
        rise: 2.75,
        side: 1.375,
        inner: 1.375,
        outer: 3.1875,
        fan: true,
        lamp: Some(PIER_URN),
        skirt: None,
        well: SQUARE,
        last: None,
    },
    Kind {
        part: "grand_stair_top",
        rise: 2.875,
        side: 1.4375,
        inner: 1.375,
        outer: 3.1875,
        fan: true,
        lamp: Some(CHERUB),
        skirt: None,
        well: Well {
            part: "grand_well_boat",
            side: "grand_bay_boat_side",
            corner: None,
            bow: Some(Bow {
                part: "grand_bay_boat_bow",
                back: 2.90625,
                shoulder: 1.5,
            }),
        },
        last: None,
    },
    Kind {
        part: DINING,
        rise: 3.1875,
        side: 1.4375,
        inner: 1.375,
        outer: 3.1875,
        fan: true,
        lamp: Some(CANDELABRUM),
        skirt: None,
        well: SQUARE,
        last: None,
    },
    Kind {
        part: "grand_stair_narrow",
        rise: 2.75,
        side: 1.375,
        inner: 1.0,
        outer: 2.875,
        fan: false,
        lamp: None,
        skirt: Some("grand_skirt_narrow"),
        well: Well {
            part: "grand_well_narrow",
            corner: None,
            ..SQUARE
        },
        last: None,
    },
    Kind {
        part: "grand_stair_aft",
        rise: 2.75,
        side: 1.375,
        inner: 1.25,
        outer: 3.0,
        fan: true,
        lamp: Some(PIER_URN),
        skirt: Some("grand_skirt_aft"),
        well: Well {
            part: "grand_well_aft",
            corner: None,
            ..SQUARE
        },
        last: Some(Well {
            part: "grand_well_aft_top",
            side: "grand_bay_aft_side",
            corner: None,
            bow: Some(Bow {
                part: "grand_bay_aft_bow",
                back: 1.3125,
                shoulder: 0.65625,
            }),
        }),
    },
];

pub const COLUMN: &str = "grand_column";
const URN: &str = "grand_urn";
const CLOCK: &str = "grand_clock";
/// tools/models/staircase.py's domes by their openings' length.
const DOMES: [DomeKind; 2] = [
    DomeKind {
        long: 5.3125,
        parts: ["grand_dome", "grand_dome_roof"],
        glass: [0.40, 1.45],
    },
    DomeKind {
        long: 4.125,
        parts: ["grand_dome_aft", "grand_dome_aft_roof"],
        glass: [0.32, 1.18],
    },
];

struct DomeKind {
    long: f64,
    /// From within and from her roof.
    parts: [&'static str; 2],
    /// Its foot's height over the ceiling and its crown's.
    glass: [f64; 2],
}

/// Off an opening's length and breadth, for a square pane as large as the oval of glass in it.
const RING: f64 = 0.8;

pub(crate) const CASTING: &[&str] = &[
    "grand_stair_main",
    "grand_stair_top",
    "grand_stair_dining",
    "grand_stair_narrow",
    "grand_stair_aft",
    "grand_skirt_narrow",
    "grand_skirt_aft",
    "grand_well_main",
    "grand_well_boat",
    "grand_well_narrow",
    "grand_well_aft",
    "grand_well_aft_top",
    COLUMN,
    "grand_cherub",
    "grand_dome_roof",
    "grand_dome_aft_roof",
];

/// One storey, where it stands in her.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storey {
    pub kind: &'static Kind,
    /// Where its first step begins fore and aft, her centreline, the deck it stands on.
    pub foot: f64,
    pub middle: f64,
    pub deck: f64,
    pub lowest: bool,
    pub highest: bool,
}

/// A stretch of a gallery's balustrade, broken out where a railing of her data it stands for is.
#[derive(Clone, Debug, PartialEq)]
pub struct Bay {
    /// None where two newels fill it.
    pub part: Option<&'static str>,
    pub place: Mat4,
    /// By her railings' numbers.
    pub spans: Vec<usize>,
}

impl Bay {
    /// The railing a place of it stands for: the nearest on her plan.
    pub fn span_at(&self, layout: &ShipLayout, at: Vec3) -> Option<usize> {
        let at = Vec2::new(at.x as f64, at.z as f64);
        let off = |span: usize| {
            let rail = &layout.railings[span];
            let near = Geometry2D::get_closest_point_to_segment(at, rail.from, rail.to);
            (near - at).length_squared()
        };
        let spans = self.spans.iter().copied();
        spans.min_by(|&a, &b| off(a).total_cmp(&off(b)))
    }
}

/// What burns on a middle pier, lit as the lamp in it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flame {
    pub part: &'static str,
    pub place: Mat4,
    /// Her layout's metres, and the floor of the hall it lights.
    pub light: SimVec3,
    pub floor: f64,
}

/// The glass over a staircase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dome {
    pub parts: [&'static str; 2],
    pub middle: Vec2,
    pub opening: Rect2,
    /// The ceiling it opens in, the foot and the crown of its glass within, and the roof over it.
    pub ceiling: f64,
    pub glass: f64,
    pub crown: f64,
    pub roof: f64,
}

/// Every grand staircase of a ship, with what of her data these models are drawn for.
#[derive(Clone, Debug, Default)]
pub struct Grand {
    pub storeys: Vec<Storey>,
    pub bays: Vec<Bay>,
    pub domes: Vec<Dome>,
    ramps: HashSet<usize>,
    platforms: HashSet<usize>,
    blockers: HashSet<usize>,
    sunk: HashSet<usize>,
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < NEAR
}

impl Kind {
    /// How many steps a rise has, their depth over a run and their height.
    fn steps(rise: f64, run: f64) -> (usize, f64, f64) {
        let count = (rise / RISER).round();
        (count as usize, run / count, rise / count)
    }

    fn landing(&self) -> f64 {
        self.rise - self.side
    }

    /// Of the middle flight's fan, so far on from its first step.
    pub fn half_width(&self, x: f64) -> f64 {
        if !self.fan {
            return self.inner;
        }
        let t = ((x - FOOT) / (RUN - FOOT)).clamp(0.0, 1.0);
        self.inner + (FAN - self.inner) * (1.0 - t).powf(1.8)
    }

    fn bowed(&self) -> f64 {
        BOWED[usize::from(!self.fan)]
    }

    /// Where the middle flight's front `k` is on her centreline: level, over its width, with (k + ½)'s.
    fn front(&self, k: usize) -> f64 {
        let (_, going, _) = Self::steps(self.landing(), RUN);
        let on = (k as f64 + 0.5) * going;
        let wide = self.half_width(on);
        on - wide * wide / (6.0 * self.bowed())
    }
}

impl Storey {
    pub fn top(&self) -> f64 {
        self.deck + self.kind.rise
    }

    pub fn landing(&self) -> f64 {
        self.deck + self.kind.landing()
    }

    pub fn end(&self) -> f64 {
        self.foot + RUN + DEEP
    }

    pub(crate) fn plan(&self) -> Rect2 {
        Rect2::from_xywh(
            self.foot,
            self.middle - self.kind.outer,
            RUN + DEEP,
            2.0 * self.kind.outer,
        )
    }

    fn well(&self) -> &'static Well {
        match &self.kind.last {
            Some(last) if self.highest => last,
            _ => &self.kind.well,
        }
    }

    fn holds(&self, area: Rect2, low: f64, high: f64) -> bool {
        self.plan().grow(0.15).encloses(area)
            && low > self.deck - 0.5
            && high < self.top() + 1.3
            && high > self.deck + 0.1
    }

    fn at(&self, x: f64, over: f64, z: f64) -> Vec3 {
        axes::point_of(self.foot + x, self.deck + over, self.middle + z)
    }

    /// The top of its middle pier.
    fn pier(&self) -> Mat4 {
        Mat4::from_translation(self.at(PIER[0], PIER[1], 0.0))
    }

    fn flame(&self) -> Option<Flame> {
        let (part, [x, up, z]) = self.kind.lamp.as_ref()?.burns?;
        Some(Flame {
            part,
            place: self.pier(),
            light: SimVec3::new(
                self.foot + PIER[0] + x,
                self.deck + PIER[1] + up,
                self.middle + z,
            ),
            floor: self.deck,
        })
    }

    fn backs(&self, x: f64, floor: f64) -> bool {
        near_wall(x - self.end()) && floor > self.deck - 0.5 && floor < self.top() + 0.5
    }

    /// Over its steps, or over the opening it climbs through or stands in, and a little round them.
    pub fn takes(&self, point: Vec2, floor: f64) -> bool {
        if floor < self.deck - 0.5 || floor > self.top() + 0.5 {
            return false;
        }
        let bow = self.well().bow.as_ref().map_or(0.0, |bow| bow.back);
        let plan = self.plan();
        let area = Rect2::new(
            plan.position - Vec2::new(bow + BEFORE, BESIDE),
            plan.size + Vec2::new(bow + BEFORE + BEHIND, 2.0 * BESIDE),
        );
        area.has_point(point)
    }

    /// The top of the step drawn under a place of its plan, from the deck it stands on.
    fn step(&self, x: f64, z: f64) -> f64 {
        let kind = self.kind;
        let (along, off) = (x - self.foot, (z - self.middle).abs());
        if along < RUN {
            let (count, _, high) = Kind::steps(kind.landing(), RUN);
            let bow = off * off / (2.0 * kind.bowed());
            let climbed = (0..count).filter(|&k| kind.front(k) + bow <= along).count();
            return climbed as f64 * high;
        }
        let (count, going, high) = Kind::steps(kind.side, kind.outer - kind.inner);
        let climbed = ((off - kind.inner) / going + 0.5).floor();
        kind.landing() + climbed.clamp(0.0, count as f64) * high
    }

    /// The steps drawn over one of her ramps, for the water that runs down them.
    fn steps(&self, ramp: &ShipRamp) -> Option<StairSteps> {
        let plain = StairSteps::of(ramp)?;
        let kind = self.kind;
        if ramp.axis == RampAxis::X {
            let (count, going, high) = Kind::steps(kind.landing(), RUN);
            let half = count / 2;
            let upper = ramp.area.position.x > self.foot + NEAR;
            let first = if upper { half } else { 0 };
            let from = ramp.area.position.x - self.foot;
            let corner = axes::point_of(ramp.area.position.x, self.deck, ramp.area.position.y);
            return Some(StairSteps {
                corner,
                count: if upper { count - half } else { half },
                going: going as f32,
                step: high as f32,
                first: [
                    (kind.front(first) - from) as f32,
                    ((first + 1) as f64 * high) as f32,
                ],
                bow: Some([
                    kind.bowed() as f32,
                    (self.middle - ramp.area.position.y) as f32,
                ]),
                ..plain
            });
        }
        let (count, going, high) = Kind::steps(kind.side, kind.outer - kind.inner);
        let half = count / 2;
        let start = (ramp.base() - self.landing()).max(0.0);
        let upper = start > high;
        let first = if upper { half } else { 0 };
        let off = if upper {
            kind.outer - ramp.area.size.y - kind.inner
        } else {
            0.0
        };
        Some(StairSteps {
            count: if upper { count - half } else { half },
            going: going as f32,
            step: high as f32,
            first: [
                ((first as f64 + 0.5) * going - off) as f32,
                ((first + 1) as f64 * high - start) as f32,
            ],
            ..plain
        })
    }

    fn bays(&self, layout: &ShipLayout) -> Vec<Bay> {
        let (kind, well) = (self.kind, self.well());
        let aft = well.bow.as_ref().map_or(FOOT, |bow| -bow.shoulder);
        let line = kind.outer + PROUD;
        let railed = |holds: &dyn Fn(Vec2) -> bool| -> Vec<usize> {
            let on = |platform: i32| near(layout.platforms[platform as usize].height, self.top());
            (layout.railings.iter().enumerate())
                .filter(|(_, rail)| on(rail.platform))
                .filter(|(_, rail)| {
                    let middle = (rail.from + rail.to) * 0.5;
                    holds(middle - Vec2::new(self.foot, self.middle))
                })
                .map(|(index, _)| index)
                .collect()
        };
        let place = |x: f64, z: f64| Mat4::from_translation(self.at(x, kind.rise, z));
        let mut bays = Vec::new();
        for side in [-1.0, 1.0] {
            bays.push(Bay {
                part: Some(well.side),
                place: place((aft + RUN) * 0.5, side * line),
                spans: railed(&|at| {
                    (at.y * side - kind.outer).abs() < 0.1 && at.x > aft - 0.05 && at.x < RUN + 0.05
                }),
            });
            if well.bow.is_none() {
                bays.push(Bay {
                    part: well.corner,
                    place: place(FOOT, side * (FAN + line) * 0.5)
                        * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    spans: railed(&|at| {
                        (at.x - FOOT).abs() < 0.1 && at.y * side > 2.0 && at.y * side < line
                    }),
                });
            }
        }
        let Some(bow) = &well.bow else {
            return bays;
        };
        let (radius, spread) = bow.circle(line);
        let half = (spread - CLEAR / radius) / FIFTHS as f64;
        let centre = radius - bow.back;
        let fifth = |at: Vec2| {
            let turned = at.y.atan2(centre - at.x);
            ((turned / half + FIFTHS as f64) * 0.5).clamp(0.0, FIFTHS as f64 - 1.0) as usize
        };
        for number in 0..FIFTHS {
            let turned = half * (2.0 * number as f64 + 1.0 - FIFTHS as f64);
            let off = Vec2::new(self.foot, self.middle);
            let mut spans = railed(&|at| at.x < aft - 0.02 && at.x > -bow.back - 0.1);
            spans.retain(|&index| {
                let rail = &layout.railings[index];
                let ends = [fifth(rail.from - off), fifth(rail.to - off)];
                (ends[0].min(ends[1])..=ends[0].max(ends[1])).contains(&number)
            });
            bays.push(Bay {
                part: Some(bow.part),
                place: place(centre, 0.0) * Mat4::from_rotation_y(turned as f32),
                spans,
            });
        }
        bays
    }

    fn dress(&self, fittings: &mut Fittings, above: Option<&Storey>) {
        let (kind, well) = (self.kind, self.well());
        let layout = fittings.layout();
        let inside = fittings.inside(self.at(-0.5, 1.0, 0.0));
        let place = Mat4::from_translation(self.at(0.0, 0.0, 0.0));
        fittings.add(kind.part, place, inside);
        if let (Some(skirt), true) = (kind.skirt, self.lowest) {
            fittings.add(skirt, place, inside);
        }
        if let Some(lamp) = &kind.lamp {
            fittings.add(lamp.part, self.pier(), inside);
        }
        fittings.add(
            well.part,
            Mat4::from_translation(self.at(0.0, kind.rise, 0.0)),
            inside,
        );

        // On its pedestals: columns to the beam over them, urns where none is.
        let aft = well.bow.as_ref().map_or(FOOT, |bow| -bow.shoulder);
        let line = kind.outer + PROUD;
        // A square corner too near the fan's newel of the next storey has no pedestal of its own.
        let crowded = well.bow.is_none() && line - FAN < 0.2;
        for (x, side) in [(aft, -1.0), (aft, 1.0), (RUN, -1.0), (RUN, 1.0)] {
            if crowded && x == aft {
                continue;
            }
            let z = side * line;
            let head = match above {
                Some(above) if near(above.kind.outer, kind.outer) => above.top() - BEAM,
                Some(_) => f64::NAN,
                None => {
                    let over = Vec2::new(self.foot + x, self.middle + z * 1.05);
                    ceiling(layout, over, self.top())
                }
            };
            let foot = self.at(x, kind.rise + PEDESTAL, z);
            let high = head - self.top() - PEDESTAL;
            if (0.6..3.0).contains(&high) {
                let size = Vec3::new(GIRTH, high as f32, GIRTH);
                fittings.add(
                    COLUMN,
                    Mat4::from_translation(foot) * Mat4::from_scale(size),
                    inside,
                );
            } else {
                fittings.add(URN, Mat4::from_translation(foot), inside);
            }
        }

        if kind.part == "grand_stair_top" {
            let at = self.at(RUN + DEEP - PANELLED, kind.landing(), 0.0);
            fittings.add(CLOCK, Mat4::from_translation(at), inside);
        }
    }
}

fn near_wall(off: f64) -> bool {
    off.abs() < 0.15
}

impl Bow {
    /// Its radius, and half the angle it turns through.
    fn circle(&self, reach: f64) -> (f64, f64) {
        let sag = self.back - self.shoulder;
        let radius = (reach * reach + sag * sag) / (2.0 * sag);
        (radius, (reach / radius).asin())
    }
}

/// The lowest underside a head clears over a deck; NaN under the open sky.
fn ceiling(layout: &ShipLayout, point: Vec2, deck: f64) -> f64 {
    let over = deck + 1.9;
    let decks = layout.platforms.iter().filter(|p| !p.in_a_stair());
    let decks = decks.filter(|p| p.height > over && p.contains(point.x, point.y));
    let decks = decks.map(|p| p.height - DECK_THICKNESS as f64);
    let roofs = layout
        .blockers
        .iter()
        .filter(|b| b.name != ShipBlocker::STAIR_DOME);
    let roofs = roofs.filter(|b| b.bottom > over && b.area.has_point(point));
    decks
        .chain(roofs.map(|b| b.bottom))
        .min_by(f64::total_cmp)
        .unwrap_or(f64::NAN)
}

fn storeys(layout: &ShipLayout) -> Vec<Storey> {
    let landings = layout.platforms.iter();
    let landings = landings.filter(|p| p.name == ShipPlatform::HALF_LANDING);
    let mut found: Vec<Storey> = landings
        .filter_map(|landing| {
            let level = landing.height;
            let foot = landing.area.position.x - RUN;
            let deck = (layout.ramps.iter())
                .find(|r| {
                    r.axis == RampAxis::X
                        && near(r.area.position.x, foot)
                        && (0.1..2.0).contains(&(level - r.start_height))
                        && r.end_height > r.start_height
                })?
                .start_height;
            let climbs = |r: &&ShipRamp| {
                r.axis == RampAxis::Z && near(r.area.position.x, landing.area.position.x)
            };
            let top = (layout.ramps.iter().filter(climbs))
                .map(|r| r.start_height.max(r.end_height))
                .filter(|head| (0.1..2.0).contains(&(head - level)))
                .max_by(f64::total_cmp)?;
            let kind = KINDS.iter().find(|kind| {
                near(kind.rise, top - deck)
                    && near(kind.side, top - level)
                    && near(kind.inner * 2.0, landing.area.size.y)
            })?;
            Some(Storey {
                kind,
                foot,
                middle: landing.area.get_center().y,
                deck,
                lowest: false,
                highest: false,
            })
        })
        .collect();
    found.sort_by(|a, b| a.foot.total_cmp(&b.foot).then(a.deck.total_cmp(&b.deck)));
    let whole = found.clone();
    for storey in &mut found {
        let stacked = |other: &Storey| near(other.foot, storey.foot);
        storey.lowest = !(whole.iter()).any(|o| stacked(o) && near(o.top(), storey.deck));
        storey.highest = !(whole.iter()).any(|o| stacked(o) && near(o.deck, storey.top()));
    }
    found
}

fn domes(layout: &ShipLayout, storeys: &[Storey]) -> Vec<Dome> {
    let glazed = layout
        .blockers
        .iter()
        .filter(|b| b.name == ShipBlocker::STAIR_DOME);
    let mut openings: Vec<(Rect2, f64)> = Vec::new();
    for pane in glazed {
        let beside = openings
            .iter_mut()
            .find(|(o, _)| o.grow(0.1).intersects(pane.area, true));
        match beside {
            Some((opening, _)) => *opening = opening.merge(pane.area),
            None => openings.push((pane.area, pane.bottom)),
        }
    }
    openings
        .into_iter()
        .filter_map(|(opening, roof)| {
            let kind = DOMES.iter().find(|kind| near(kind.long, opening.size.x))?;
            let middle = opening.get_center();
            let beside = middle + Vec2::new(opening.size.x * 0.5 + 0.1, 0.0);
            let off = |storey: &&Storey| (storey.foot - middle.x).abs();
            let highest = storeys.iter().filter(|storey| storey.highest);
            let hall = highest.min_by(|a, b| off(a).total_cmp(&off(b)))?.top();
            let ceiling = ceiling(layout, beside, hall);
            Some(Dome {
                parts: kind.parts,
                middle,
                opening,
                ceiling,
                glass: ceiling + kind.glass[0],
                crown: ceiling + kind.glass[1],
                roof,
            })
        })
        .collect()
}

impl Grand {
    /// Every ramp's as they are drawn, by its number.
    pub fn stairs_drawn(layout: &ShipLayout) -> Vec<Option<StairSteps>> {
        let grand = Grand::of(layout);
        (layout.ramps.iter().enumerate())
            .map(|(index, ramp)| (grand.steps(layout, index)).or_else(|| StairSteps::of(ramp)))
            .collect()
    }

    pub fn of(layout: &ShipLayout) -> Grand {
        let storeys = storeys(layout);
        if storeys.is_empty() {
            return Grand::default();
        }
        let held = |area: Rect2, low: f64, high: f64| {
            storeys.iter().find(|storey| storey.holds(area, low, high))
        };
        let mut grand = Grand {
            bays: storeys.iter().flat_map(|s| s.bays(layout)).collect(),
            domes: domes(layout, &storeys),
            ..Grand::default()
        };
        for (index, ramp) in layout.ramps.iter().enumerate() {
            let (low, high) = (ramp.base(), ramp.start_height.max(ramp.end_height));
            if held(ramp.area, low, high).is_some_and(|storey| low > storey.deck - NEAR) {
                grand.ramps.insert(index);
            }
        }
        for (index, platform) in layout.platforms.iter().enumerate() {
            let level = platform.height;
            if platform.in_a_stair() && held(platform.area, level, level).is_some() {
                grand.platforms.insert(index);
            }
        }
        for (index, blocker) in layout.blockers.iter().enumerate() {
            if blocker.name == ShipBlocker::STAIR_DOME {
                grand.blockers.insert(index);
                continue;
            }
            if !blocker.in_a_stair() {
                continue;
            }
            let Some(storey) = held(blocker.area, blocker.bottom, blocker.top) else {
                continue;
            };
            if blocker.name == ShipBlocker::STAIR_RAIL || storey.kind.fan {
                grand.blockers.insert(index);
            } else if blocker.bottom > storey.deck - NEAR {
                grand.sunk.insert(index);
            }
        }
        grand.storeys = storeys;
        grand
    }

    pub fn ramp(&self, index: usize) -> bool {
        self.ramps.contains(&index)
    }

    pub fn platform(&self, index: usize) -> bool {
        self.platforms.contains(&index)
    }

    /// Drawn `SUNK` under its top, for the stair over it to hide.
    pub fn sunk(&self, index: usize) -> bool {
        self.sunk.contains(&index)
    }

    /// The top of the step drawn at a place, within a stride of its height.
    pub fn step(&self, at: SimVec3) -> Option<f64> {
        (self.storeys.iter())
            .filter(|storey| storey.plan().has_point(Vec2::new(at.x, at.z)))
            .map(|storey| storey.deck + storey.step(at.x, at.z))
            .find(|top| (top - at.y).abs() < 0.65)
    }

    pub fn steps(&self, layout: &ShipLayout, index: usize) -> Option<StairSteps> {
        if !self.ramp(index) {
            return None;
        }
        let ramp = &layout.ramps[index];
        let high = ramp.start_height.max(ramp.end_height);
        (self.storeys.iter())
            .find(|storey| storey.holds(ramp.area, ramp.base(), high))
            .and_then(|storey| storey.steps(ramp))
    }

    pub fn takes(&self, point: Vec2, floor: f64) -> bool {
        self.storeys.iter().any(|storey| storey.takes(point, floor))
    }

    /// Where the flight one comes down to dinner by begins, on the deck at `floor`.
    pub(crate) fn dinner_foot(&self, floor: f64) -> Option<Vec2> {
        let mut storeys = self.storeys.iter();
        let storey = storeys.find(|s| s.kind.part == DINING && near(s.deck, floor))?;
        Some(Vec2::new(storey.foot, storey.middle))
    }

    pub fn flames(&self) -> impl Iterator<Item = Flame> + '_ {
        self.storeys.iter().filter_map(Storey::flame)
    }

    /// Whether a room is a hall one climbs from or to: its clock and its dome come with the stair.
    pub fn within(&self, room: &ShipRoom) -> bool {
        self.storeys.iter().any(|storey| {
            let level = near(room.floor_height, storey.deck);
            (level || near(room.floor_height, storey.top()))
                && room.area.intersects(storey.plan(), false)
        })
    }

    /// Whether a wall across her is the one behind a landing, whose panels come with the stair.
    pub fn backs(&self, x: f64, off: Range<f64>, floor: f64) -> bool {
        self.storeys.iter().any(|storey| {
            let reach = storey.kind.outer + 0.1;
            storey.backs(x, floor)
                && off.start < storey.middle + reach
                && off.end > storey.middle - reach
        })
    }
}

fn parts() -> impl Iterator<Item = &'static str> {
    let wells = KINDS
        .iter()
        .flat_map(|kind| [Some(&kind.well), kind.last.as_ref()]);
    let wells = wells.flatten().flat_map(|well| {
        let bow = well.bow.as_ref().map(|bow| bow.part);
        [Some(well.part), Some(well.side), well.corner, bow]
    });
    let stairs = KINDS.iter().flat_map(|kind| {
        let lamp = kind.lamp.as_ref();
        let burns = lamp.and_then(|lamp| lamp.burns).map(|(part, _)| part);
        [
            Some(kind.part),
            lamp.map(|lamp| lamp.part),
            burns,
            kind.skirt,
        ]
    });
    let domes = DOMES.iter().flat_map(|kind| kind.parts).map(Some);
    let rest = [Some(COLUMN), Some(CLOCK), Some(URN)];
    wells.chain(stairs).chain(domes).chain(rest).flatten()
}

pub fn has(kit: &dyn Kit) -> bool {
    parts().all(|part| kit.has(part))
}

/// What her body leaves to these models.
pub fn drawn(layout: &ShipLayout) -> Vec<usize> {
    let mut drawn: Vec<usize> = Grand::of(layout).blockers.into_iter().collect();
    drawn.sort_unstable();
    drawn
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let grand = Grand::of(fittings.layout());
    for storey in &grand.storeys {
        let above =
            |other: &&Storey| near(other.foot, storey.foot) && near(other.deck, storey.top());
        storey.dress(fittings, grand.storeys.iter().find(above));
    }
    for (number, bay) in grand.bays.iter().enumerate() {
        if let Some(part) = bay.part {
            let at = bay.place.w_axis.truncate();
            let inside = fittings.inside(at + Vec3::Y);
            fittings.add_bay(part, bay.place, inside, number);
        }
    }
    for dome in &grand.domes {
        let at = |up: f64| axes::point_of(dome.middle.x, up, dome.middle.y);
        let [within, without] = dome.parts;
        let day = Coats {
            recoated: vec![(Finish::Glass, Finish::Milk)],
            ..Coats::default()
        };
        fittings.add_coated(within, Mat4::from_translation(at(dome.ceiling)), true, day);
        let lit = Coats {
            glazed: Some(Finish::Curtained),
            ..Coats::default()
        };
        fittings.add_coated(without, Mat4::from_translation(at(dome.roof)), false, lit);
        // Once for the hall under it, and once for its own drum.
        for height in [dome.ceiling, (dome.glass + dome.crown) * 0.5] {
            fittings.daylit.push(Pane {
                at: at(height),
                inward: Vec3::NEG_Y,
                wide: (dome.opening.size.x - RING) as f32,
                high: (dome.opening.size.y - RING) as f32,
            });
        }
    }
}
