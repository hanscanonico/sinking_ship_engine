//! What lies about her open decks by her trade (ADR 0162): drawn only, no body is held off it.

use crate::axes;
use crate::deck_light_places::is_helm;
use crate::end_deck::{side_rail, EndDeck};
use crate::fittings::{facing, stand_scaled, way, Coats, Fittings, Kit};
use crate::flags;
use crate::house_dressing::{self, Before};
use crate::house_trim::{self, PortLights};
use crate::hull_shape::HullShape;
use crate::maths::fnv1a;
use crate::mooring_fittings;
use crate::rig_fittings;
use crate::room_walls;
use crate::sail_rig;
use crate::ship_looks::{self, Trade};
use crate::spars;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_prop::ShipProp;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;

/// A model against a wall or a rail (tools/models/deck_life.py): metres along it, out and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ware {
    pub part: &'static str,
    pub wide: f64,
    pub deep: f64,
    pub tall: f64,
    /// Only where her length runs along the wall: a chair looks out to sea.
    pub abeam: bool,
}

const fn ware(part: &'static str, wide: f64, deep: f64, tall: f64) -> Ware {
    Ware {
        part,
        wide,
        deep,
        tall,
        abeam: false,
    }
}

pub const BARREL: Ware = ware("barrel", 0.58, 0.58, 0.84);
pub const FISH_BOXES: Ware = ware("fish_boxes", 0.78, 0.46, 0.62);
pub const LUGGAGE: Ware = ware("luggage", 1.02, 0.52, 0.92);
pub const FOLDED: Ware = ware("folded_chairs", 0.64, 0.35, 1.12);
pub const CHAIR: Ware = Ware {
    abeam: true,
    ..ware("steamer_chair", 1.52, 0.61, 0.88)
};
pub const MOP: Ware = ware("mop_bucket", 0.5, 0.32, 1.34);
pub const NET: Ware = ware("trawl_net", 1.56, 0.58, 0.44);
pub const SACKS: Ware = ware("coal_sacks", 1.2, 0.48, 0.49);
pub const CREELS: Ware = ware("creels", 0.64, 0.45, 0.69);

pub const HANK: &str = "rope_hank";
pub const FENDER: &str = "rope_fender";
pub const STAFF: &str = "ensign_staff";
pub const SIGNAL_MAST: &str = "signal_mast";
pub const SEARCH_LIGHT: &str = "search_light";
const PARTS: [&str; 14] = [
    BARREL.part,
    FISH_BOXES.part,
    LUGGAGE.part,
    FOLDED.part,
    CHAIR.part,
    MOP.part,
    NET.part,
    SACKS.part,
    CREELS.part,
    HANK,
    FENDER,
    STAFF,
    SIGNAL_MAST,
    SEARCH_LIGHT,
];
pub(crate) const CASTING: &[&str] = &PARTS;

/// A coil hung on its pin: its pin over the deck, how far it hangs, half its width.
pub(crate) const HANK_UP: f64 = 1.45;
pub(crate) const HANK_LONG: f64 = 0.72;
pub(crate) const HANK_HALF: f64 = 0.2;

pub const STAFF_TALL: f64 = 2.6;
pub const MAST_TALL: f64 = 4.2;
pub const YARD_UP: f64 = 3.1;
pub const YARD_HALF: f64 = 1.3;

/// Bare deck kept before a piece, round a start and round a ladder.
pub(crate) const PASSAGE: f64 = 0.9;
/// Bare deck kept past either end of a ware: none stands in a corner a body turns.
pub(crate) const BESIDE: f64 = 0.45;
pub(crate) const START_CLEAR: f64 = 0.9;
pub(crate) const DOOR_CLEAR: f64 = 0.45;
pub(crate) const APART: f64 = 0.25;

/// Each a loose prop of her data, its kind its part, with its kilograms (ADR 0280).
pub const WARES: [(Ware, f64); 8] = [
    (BARREL, 60.0),
    (FISH_BOXES, 25.0),
    (LUGGAGE, 40.0),
    (FOLDED, 15.0),
    (CHAIR, 12.0),
    (MOP, 6.0),
    (SACKS, 100.0),
    (CREELS, 12.0),
];

/// Degrees of slope a ware holds at, and the m/s² it slides against: her loose furniture's.
const WARE_GRIP: f64 = 24.0;
const WARE_FRICTION: f64 = 8.0;
/// Metres a boxed ware's corners are rounded by, and each ware stands in from its drawn sides.
const WARE_CORNER: f64 = 0.05;
const WARE_IN: f64 = 0.01;

pub fn is_ware(kind: &str) -> bool {
    WARES.iter().any(|(ware, _)| ware.part == kind)
}

/// Her wares as her data holds them: a box each on her decks, a barrel round.
pub fn wares(placed: &[Placed]) -> Vec<ShipProp> {
    let wares = placed.iter().filter_map(|placed| {
        let (_, mass) = WARES.iter().find(|(ware, _)| ware.part == placed.part)?;
        let middle = placed.footprint.get_center();
        let half = placed.footprint.size * 0.5 - Vec2::new(WARE_IN, WARE_IN);
        let round = placed.part == BARREL.part;
        Some(ShipProp {
            kind: placed.part.to_owned(),
            pos: sim::Vec3::new(middle.x, placed.height, middle.y),
            facing_deg: placed.out.y.atan2(placed.out.x).to_degrees(),
            radius: if round { half.x } else { WARE_CORNER },
            half: if round {
                Vec2::ZERO
            } else {
                half - Vec2::new(WARE_CORNER, WARE_CORNER)
            },
            height: placed.tall,
            mass: *mass,
            grip_angle_deg: WARE_GRIP,
            friction: WARE_FRICTION,
            ..ShipProp::default()
        })
    });
    wares.collect()
}

/// Her wares laid afresh, as her data is to hold them.
pub fn laid_wares(layout: &std::sync::Arc<ShipLayout>) -> Vec<ShipProp> {
    let indoors = crate::ship_drawing::indoors(layout);
    let outdoors = |_: GVec3| false;
    let indoors: &dyn Fn(GVec3) -> bool = match &indoors {
        Some(indoors) => &**indoors,
        None => &outdoors,
    };
    let leaves = crate::furnishing::door_leaves(layout);
    let survey = crate::survey::Survey::new(layout);
    wares(&placements(layout, indoors, &leaves, survey.shell()))
}

/// Her data's text with her wares the last of her props, in place of those it held.
pub fn wared_text(text: &str, wares: &[ShipProp]) -> String {
    const EMPTY: &str = "  \"props\": [],";
    const OPEN: &str = "  \"props\": [\n";
    const SPLIT: &str = "\n    },\n";
    const CLOSE: &str = "\n    }";
    let number = crate::furnishing::number;
    let entry = |prop: &ShipProp| {
        let half = match prop.half == Vec2::ZERO {
            true => String::new(),
            false => format!(
                "      \"half\": [{}, {}],\n",
                number(prop.half.x),
                number(prop.half.y)
            ),
        };
        format!(
            "    {{\n      \"class\": \"ShipProp\",\n      \"kind\": \"{}\",\n      \"railing\": -1,\n      \
             \"pos\": [{}, {}, {}],\n      \"facing_deg\": {},\n      \"radius\": {},\n{half}      \
             \"height\": {},\n      \"mass\": {},\n      \"grip_angle_deg\": {},\n      \
             \"friction\": {}",
            prop.kind,
            number(prop.pos.x),
            number(prop.pos.y),
            number(prop.pos.z),
            number(prop.facing_deg),
            number(prop.radius),
            number(prop.height),
            number(prop.mass),
            number(prop.grip_angle_deg),
            number(prop.friction),
        )
    };
    let made = wares.iter().map(entry);
    if let Some(at) = text.find(EMPTY) {
        if wares.is_empty() {
            return text.to_owned();
        }
        let all: Vec<String> = made.collect();
        let filled = format!("{OPEN}{}{CLOSE}\n  ],", all.join(SPLIT));
        return format!("{}{filled}{}", &text[..at], &text[at + EMPTY.len()..]);
    }
    let start = text.find(OPEN).expect("her props") + OPEN.len();
    let end = start + text[start..].find("\n  ]").expect("her props' end");
    let ware = |entry: &&str| {
        WARES
            .iter()
            .any(|(ware, _)| entry.contains(&format!("\"{}\"", ware.part)))
    };
    let kept = text[start..end].split(SPLIT).filter(|entry| !ware(entry));
    let all: Vec<String> = kept
        .map(|entry| entry.trim_end_matches(CLOSE).to_owned())
        .chain(made)
        .collect();
    format!(
        "{}{}{CLOSE}{}",
        &text[..start],
        all.join(SPLIT),
        &text[end..]
    )
}

/// A fender a pace apart down her sides, closer round her bow where a tug pushes.
pub(crate) const FENDER_PITCH: f64 = 2.6;
pub(crate) const FENDER_LONG: f64 = 1.2;
pub(crate) const BOW_PITCH: f64 = 0.42;
pub(crate) const BOW_REACH: f64 = 1.3;

/// What a trade keeps by its houses' walls and by its rails, and how far apart.
pub struct Stock {
    pub walls: &'static [Ware],
    pub wall_pitch: f64,
    pub rails: &'static [Ware],
    pub rail_pitch: f64,
    pub hanks: bool,
    pub fenders: bool,
}

pub fn stock(trade: Trade) -> Stock {
    const NONE: Stock = Stock {
        walls: &[],
        wall_pitch: 1.0,
        rails: &[],
        rail_pitch: 1.0,
        hanks: false,
        fenders: false,
    };
    match trade {
        Trade::None => NONE,
        Trade::Harbour => Stock {
            walls: &[SACKS, MOP, BARREL],
            wall_pitch: 1.6,
            rails: &[BARREL, SACKS],
            rail_pitch: 3.4,
            hanks: true,
            fenders: true,
        },
        Trade::Fishing => Stock {
            walls: &[FISH_BOXES, CREELS, MOP, BARREL],
            wall_pitch: 1.3,
            rails: &[NET, FISH_BOXES, CREELS, NET, BARREL],
            rail_pitch: 2.3,
            hanks: true,
            fenders: true,
        },
        Trade::Excursion => Stock {
            walls: &[CHAIR, LUGGAGE, CHAIR, FOLDED, CHAIR, MOP],
            wall_pitch: 1.9,
            rails: &[],
            hanks: false,
            ..NONE
        },
        Trade::Sail => Stock {
            walls: &[BARREL, MOP, SACKS],
            wall_pitch: 1.7,
            rails: &[BARREL, SACKS],
            rail_pitch: 6.5,
            hanks: true,
            fenders: false,
        },
        Trade::Cargo => Stock {
            walls: &[BARREL, MOP, SACKS, BARREL],
            wall_pitch: 2.6,
            rails: &[SACKS, BARREL],
            rail_pitch: 11.0,
            hanks: true,
            fenders: false,
        },
        // Her passengers' trunks were struck below before she sailed.
        Trade::Liner => Stock {
            walls: &[CHAIR, CHAIR, CHAIR, CHAIR, CHAIR, FOLDED],
            wall_pitch: 1.75,
            ..NONE
        },
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    /// In her plan, over `height`; nothing for what hangs or stands out of a body's way.
    pub footprint: Rect2,
    pub height: f64,
    pub tall: f64,
    /// The way its front looks, in her plan; nought for what hangs.
    pub out: Vec2,
}

/// A pole flags fly from: its foot, the way it leans, and its size over its model's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pole {
    pub foot: GVec3,
    pub up: GVec3,
    pub size: f32,
}

impl Pole {
    /// `up` in the model's metres.
    pub fn at(&self, up: f64) -> GVec3 {
        self.foot + self.up * (up as f32 * self.size)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Poles {
    pub ensign: Option<Pole>,
    pub jack: Option<Pole>,
    /// On her wheelhouse, where she has no mast to hoist a signal on.
    pub signal: Option<Pole>,
}

/// Aft from upright, degrees.
pub(crate) const RAKE: f64 = 12.0;
/// In from her deck's end.
pub(crate) const STAFF_IN: f64 = 0.22;

/// A staff grows with her: the model's on a tug of 25 m, twice that on a liner.
fn staff_size(layout: &ShipLayout) -> f32 {
    let (low, high) = span(layout);
    ((high - low) as f32 / 110.0).clamp(0.85, 2.1)
}

fn span(layout: &ShipLayout) -> (f64, f64) {
    layout.platforms.iter().fold((0.0, 0.0), |(low, high), p| {
        (
            f64::min(low, p.area.position.x),
            f64::max(high, p.area.end().x),
        )
    })
}

pub fn poles(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Poles {
    if ship_looks::of(&layout.resource_name).trade == Trade::None {
        return Poles::default();
    }
    let size = staff_size(layout);
    let staff = |toward: f64| {
        let deck = EndDeck::of(layout, indoors, toward)?;
        let end = if toward > 0.0 {
            deck.spread.end().x
        } else {
            deck.spread.position.x
        };
        let x = end - toward * STAFF_IN;
        let (port, starboard) = deck.across(x)?;
        let rake = RAKE.to_radians();
        let lean = toward * rake.sin();
        Some(Pole {
            foot: axes::point_of(x, deck.height, (port + starboard) * 0.5),
            up: axes::point_of(lean, rake.cos(), 0.0),
            size,
        })
    };
    let masted = !sail_rig::masts(layout).is_empty();
    Poles {
        ensign: staff(-1.0),
        // A bowsprit stands where a sailing ship's jack would.
        jack: (!sail_rig::under_sail(layout))
            .then(|| staff(1.0))
            .flatten(),
        signal: helm_roof(layout).filter(|_| !masted).map(|roof| Pole {
            foot: axes::point_of(
                roof.area.position.x + roof.area.size.x * 0.3,
                roof.top,
                roof.area.get_center().y,
            ),
            up: GVec3::Y,
            size: 1.0,
        }),
    }
}

struct Roof {
    area: Rect2,
    top: f64,
}

/// How high the walls round a room stand, where she has any.
pub(crate) fn walls_top(layout: &ShipLayout, room: &ShipRoom) -> Option<f64> {
    let round = room.area.grow(0.4);
    layout
        .blockers
        .iter()
        .filter(|b| {
            room_walls::is_wall(b)
                && (b.bottom - room.floor_height).abs() < 0.1
                && round.encloses(b.area)
        })
        .map(|b| b.top)
        .max_by(f64::total_cmp)
}

fn helm_roof(layout: &ShipLayout) -> Option<Roof> {
    let helm = layout.rooms.iter().find(|room| is_helm(layout, room))?;
    Some(Roof {
        area: helm.area,
        top: walls_top(layout, helm)? + house_trim::ROOF_THICK as f64,
    })
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let Some(indoors) = fittings.indoors() else {
        return;
    };
    let layout = fittings.layout();
    let leaves: Vec<(Rect2, f64)> = fittings
        .leaves()
        .iter()
        .copied()
        .zip(fittings.leaves_at().iter().copied())
        .collect();
    let survey = std::sync::Arc::clone(fittings.survey());
    let props = fittings.layout().props.clone();
    for placed in placements(layout, &*indoors, &leaves, survey.shell()) {
        // A ware her data holds is drawn where the match has it (ADR 0280).
        let middle = placed.footprint.get_center();
        let stood = sim::Vec3::new(middle.x, placed.height, middle.y);
        let prop = (props.iter())
            .position(|prop| prop.kind == placed.part && prop.pos.distance_to(stood) < 0.01);
        match prop {
            Some(prop) => {
                fittings.add_loose(placed.part, placed.place, false, Coats::default(), prop);
            }
            None => fittings.add(placed.part, placed.place, false),
        }
    }
    if !rig_fittings::has(fittings.kit()) {
        return;
    }
    let stacks = spars::stacks(layout);
    for line in flags::lines(layout, Some(&*indoors)) {
        rig_fittings::set_down(fittings, &line, &stacks);
    }
}

/// By her houses' walls, then by her rails, down her sides, on her wheelhouse and at her ends.
pub fn placements(
    layout: &ShipLayout,
    indoors: &dyn Fn(GVec3) -> bool,
    leaves: &[(Rect2, f64)],
    shell: Option<&HullShape>,
) -> Vec<Placed> {
    let trade = ship_looks::of(&layout.resource_name).trade;
    if trade == Trade::None {
        return Vec::new();
    }
    // Laid as before her data held her wares: they are among her props, which a ware keeps off.
    let mut bare = None;
    if layout.props.iter().any(|prop| is_ware(&prop.kind)) {
        let mut stripped = layout.clone();
        stripped.props.retain(|prop| !is_ware(&prop.kind));
        bare = Some(stripped);
    }
    let layout = bare.as_ref().unwrap_or(layout);
    let stock = stock(trade);
    let mut laid = Laid {
        layout,
        indoors,
        moorings: mooring_fittings::placements(layout, Some(indoors)),
        placed: Vec::new(),
    };
    by_walls(&mut laid, &stock, leaves);
    by_rails(&mut laid, &stock, leaves);
    if stock.fenders {
        fenders(&mut laid, shell);
    }
    let poles = poles(layout, Some(indoors));
    for pole in [poles.ensign, poles.jack].into_iter().flatten() {
        laid.stood(STAFF, pole);
    }
    if let Some(pole) = poles.signal {
        laid.stood(SIGNAL_MAST, pole);
    }
    if !matches!(trade, Trade::Liner | Trade::Sail) {
        if let Some(roof) = helm_roof(layout) {
            let at = axes::point_of(
                roof.area.end().x - 0.45,
                roof.top,
                roof.area.get_center().y + roof.area.size.y * 0.28,
            );
            laid.placed
                .push(out_of_reach(SEARCH_LIGHT, facing(at, axes::BOW, GVec3::Y)));
        }
    }
    laid.placed
}

fn out_of_reach(part: &'static str, place: Mat4) -> Placed {
    Placed {
        part,
        place,
        footprint: Rect2::from_xywh(0.0, 0.0, 0.0, 0.0),
        height: f64::INFINITY,
        tall: 0.0,
        out: Vec2::ZERO,
    }
}

struct Laid<'a> {
    layout: &'a ShipLayout,
    indoors: &'a dyn Fn(GVec3) -> bool,
    moorings: Vec<mooring_fittings::Placed>,
    placed: Vec<Placed>,
}

impl Laid<'_> {
    fn stood(&mut self, part: &'static str, pole: Pole) {
        let starboard = axes::STARBOARD;
        let outward = starboard.cross(pole.up).normalize();
        let place = stand_scaled(
            pole.foot,
            starboard,
            outward,
            pole.up,
            GVec3::splat(pole.size),
        );
        self.placed.push(out_of_reach(part, place));
    }

    /// Whether her looks have her trade's things stand by the walls there.
    fn stocked(&self, at: Vec2, height: f64) -> bool {
        let on = ship_looks::of(&self.layout.resource_name).wares_on;
        let decks = &self.layout.platforms;
        on.is_empty()
            || on.iter().any(|stretch| {
                (stretch.from..=stretch.to).contains(&at.x)
                    && decks.iter().any(|deck| {
                        (deck.height - height).abs() < 0.02
                            && deck.name == stretch.deck
                            && deck.area.grow(BESIDE).has_point(at)
                    })
            })
    }

    /// No start, ladder, loose thing of hers, mooring nor other piece within reach of it.
    fn free(&self, area: Rect2, height: f64) -> bool {
        let room = area.grow(START_CLEAR);
        let at = |y: f64| (y - height).abs() < 0.5;
        let layout = self.layout;
        !(layout
            .spawns
            .iter()
            .any(|s| at(s.y) && room.has_point(Vec2::new(s.x, s.z)))
            || layout.ladders.iter().any(|l| {
                at(layout.platforms[l.platform as usize].height)
                    && house_dressing::crosses(room, l.from, l.to)
            })
            || layout
                .props
                .iter()
                .any(|p| at(p.pos.y) && area.grow(p.radius).has_point(Vec2::new(p.pos.x, p.pos.z)))
            || self
                .moorings
                .iter()
                .any(|m| at(m.height) && m.footprint.intersects(area, false))
            || self
                .placed
                .iter()
                .any(|p| at(p.height) && p.footprint.grow(APART * 0.5).intersects(area, false)))
    }

    /// A body's width before it free of her wares and props, and it in the way of none before.
    fn passes(&self, area: Rect2, room: Rect2, height: f64) -> bool {
        let at = |y: f64| (y - height).abs() < 0.5;
        let before = |p: &Placed| {
            let reach = p.out * PASSAGE;
            let (from, size) = (p.footprint.position, p.footprint.size);
            Rect2::from_xywh(
                from.x + reach.x.min(0.0),
                from.y + reach.y.min(0.0),
                size.x + reach.x.abs(),
                size.y + reach.y.abs(),
            )
        };
        let wares = (self.placed.iter()).filter(|p| at(p.height) && is_ware(p.part));
        let mut props = (self.layout.props.iter()).filter(|p| p.railing == -1 && at(p.pos.y));
        !wares
            .clone()
            .any(|p| p.footprint.intersects(room, false) || before(p).intersects(area, false))
            && !props.any(|p| {
                let half = p.half + Vec2::new(p.radius, p.radius);
                let stood = Rect2::new(Vec2::new(p.pos.x, p.pos.z) - half, half * 2.0);
                stood.intersects(room, false)
            })
    }

    /// On one deck or its neighbours at its height, under the sky, with nothing of hers on it.
    fn bare(&self, area: Rect2, height: f64, tall: f64, leaves: &[(Rect2, f64)]) -> bool {
        let layout = self.layout;
        let inner = area.grow(-0.02);
        let (a, b) = (inner.position, inner.end());
        let middle = area.get_center();
        let on_deck = [a, b, Vec2::new(a.x, b.y), Vec2::new(b.x, a.y), middle]
            .iter()
            .all(|&p| {
                layout
                    .platforms
                    .iter()
                    .any(|d| (d.height - height).abs() < 0.02 && d.area.grow(0.01).has_point(p))
            });
        let top = height + tall;
        on_deck
            && !(self.indoors)(axes::point_of(middle.x, height + 1.0, middle.y))
            && !layout.blockers.iter().any(|b| {
                b.bottom < top
                    && b.top > height + 0.02
                    && room_walls::plan_of(b).intersects(area, false)
            })
            && !layout.ramps.iter().any(|r| {
                r.start_height.min(r.end_height) < top
                    && r.start_height.max(r.end_height) > height - 0.5
                    && r.area.grow(DOOR_CLEAR).intersects(area, false)
            })
            && !layout.railings.iter().any(|r| {
                (layout.platforms[r.platform as usize].height - height).abs() < 0.1
                    && house_dressing::crosses(inner, r.from, r.to)
            })
            && !leaves
                .iter()
                .any(|(leaf, at)| (at - height).abs() < 0.3 && leaf.intersects(area, false))
    }

    /// Its back on the line through `at`, its front the way `out`.
    fn put(&mut self, ware: Ware, at: Vec2, out: Vec2, height: f64, askew: f32) {
        let outward = GVec3::new(out.x as f32, 0.0, out.y as f32);
        let turn = glam::Quat::from_rotation_y(askew);
        let outward = turn * outward;
        let place = facing(axes::point_of(at.x, height, at.y), outward, GVec3::Y);
        self.placed.push(Placed {
            part: ware.part,
            place,
            footprint: footprint(at, out, ware.wide, ware.deep),
            height,
            tall: ware.tall,
            out,
        });
    }
}

/// `wide` along the line through `at`, `deep` out from it.
fn footprint(at: Vec2, out: Vec2, wide: f64, deep: f64) -> Rect2 {
    let along = Vec2::new(-out.y, out.x) * (wide * 0.5);
    let (a, b) = (at - along, at + along + out * deep);
    Rect2::from_xywh(
        a.x.min(b.x),
        a.y.min(b.y),
        (a.x - b.x).abs(),
        (a.y - b.y).abs(),
    )
}

fn roll(at: Vec2, height: f64, salt: u64) -> u32 {
    let centimetres = |v: f64| ((v * 100.0).round() as i64) as u64;
    fnv1a(&[
        centimetres(at.x),
        centimetres(at.y),
        centimetres(height),
        salt,
    ])
}

/// In [-1, 1].
fn swing(roll: u32) -> f64 {
    (roll >> 8 & 0xffff) as f64 / 32767.5 - 1.0
}

fn by_walls(laid: &mut Laid, stock: &Stock, leaves: &[(Rect2, f64)]) {
    let layout = laid.layout;
    let lights = PortLights::new(layout);
    let mut next = 0;
    for wall in &layout.blockers {
        if !house_dressing::dressed(layout, wall) {
            continue;
        }
        for face in house_trim::faces(wall, Some(laid.indoors)) {
            if face.to - face.from < 1.2 {
                continue;
            }
            let Some(before) = Before::of(layout, &face, laid.indoors, leaves) else {
                continue;
            };
            let mut lit = house_trim::ports_in(&face, &lights);
            lit.extend(house_trim::windows(&face, &lit, &lights));
            let dressed = house_dressing::dressing_on(layout, &before, &lit);
            let door = house_dressing::DOOR_WIDE * 0.5 + DOOR_CLEAR;
            let mut taken: Vec<(f64, f64)> = Vec::new();
            taken.extend(dressed.doors.iter().map(|&at| (at - door, at + door)));
            let bench = house_dressing::BENCH_LONG * 0.5 + 0.15;
            taken.extend(dressed.benches.iter().map(|&at| (at - bench, at + bench)));
            let rack = crate::wall_dresser::BUCKETS_HALF + 0.1;
            taken.extend(dressed.buckets.iter().map(|&at| (at - rack, at + rack)));
            let on = |along: f64| {
                if face.along_x {
                    Vec2::new(along, face.plane)
                } else {
                    Vec2::new(face.plane, along)
                }
            };
            let out = if face.along_x {
                Vec2::new(0.0, face.side as f64)
            } else {
                Vec2::new(face.side as f64, 0.0)
            };
            let mut along = face.from + 0.5;
            let mut last = None;
            while along < face.to - 0.3 {
                let spot = roll(on(along), before.floor, 1);
                let mut wide = 0.4;
                for tried in 0..stock.walls.len() {
                    let ware = stock.walls[(next + tried) % stock.walls.len()];
                    let again = !ware.abeam && last == Some(ware.part);
                    if again || (ware.abeam && !face.along_x) {
                        continue;
                    }
                    let at = along + ware.wide * 0.5 + 0.3 * (swing(spot) + 1.0) * 0.5;
                    let (from, to) = (at - ware.wide * 0.5, at + ware.wide * 0.5);
                    let area = footprint(on(at), out, ware.wide, ware.deep);
                    // A body's width before it and past either end: no corner it would jam in.
                    let round = ware.wide + 2.0 * BESIDE;
                    let room = footprint(on(at) + out * 0.03, out, round, ware.deep + PASSAGE);
                    if to > face.to - 0.15
                        || !laid.stocked(on(at), before.floor)
                        || taken.iter().any(|&(a, b)| a < to && b > from)
                        || !before.clear(from, to, 0.0, ware.tall, ware.deep + PASSAGE)
                        || !laid.free(area, before.floor)
                        || !laid.bare(room, before.floor, ware.tall, leaves)
                        || !laid.passes(area, room, before.floor)
                    {
                        continue;
                    }
                    laid.put(ware, on(at), out, before.floor, 0.0);
                    last = Some(ware.part);
                    next += tried + 1;
                    wide = ware.wide + (stock.wall_pitch - ware.wide).max(0.15);
                    break;
                }
                along += wide;
            }
            if stock.hanks {
                hank(laid, &before, &taken, (face.from, face.to), &on, out);
            }
        }
    }
}

/// One coil to a wall, where its first clear place is, nearest the forward end.
fn hank(
    laid: &mut Laid,
    before: &Before,
    taken: &[(f64, f64)],
    (first, last): (f64, f64),
    on: &dyn Fn(f64) -> Vec2,
    out: Vec2,
) {
    let low = HANK_UP - HANK_LONG;
    let mut at = last - 0.45;
    while at > first + 0.45 {
        let (from, to) = (at - HANK_HALF, at + HANK_HALF);
        let clear = !taken.iter().any(|&(a, b)| a < to && b > from)
            && before.clear(from, to, low, HANK_UP + 0.1, 0.5)
            && !laid.placed.iter().any(|p| {
                (p.height - before.floor).abs() < 0.1
                    && p.tall > low
                    && p.footprint
                        .intersects(footprint(on(at), out, 2.0 * HANK_HALF, 0.2), false)
            });
        if clear {
            let hung = on(at);
            let place = facing(
                axes::point_of(hung.x, before.floor + HANK_UP, hung.y),
                way(out),
                GVec3::Y,
            );
            laid.placed.push(out_of_reach(HANK, place));
            return;
        }
        at -= 0.3;
    }
}

fn by_rails(laid: &mut Laid, stock: &Stock, leaves: &[(Rect2, f64)]) {
    if stock.rails.is_empty() {
        return;
    }
    let layout = laid.layout;
    let mut next = 0;
    for rail in &layout.railings {
        let height = layout.platforms[rail.platform as usize].height;
        let Some(inward) = side_rail(layout, rail.from, rail.to, height) else {
            continue;
        };
        // Her rails round her bow and stern stand where her lines are worked.
        if inward.y.abs() < 0.95 {
            continue;
        }
        let length = rail.from.distance_to(rail.to);
        let along = (rail.to - rail.from) / length;
        let mut at = 0.4 * stock.rail_pitch;
        while at < length {
            let foot = rail.from + along * at + inward * 0.1;
            let spot = roll(foot, height, 2);
            for tried in 0..stock.rails.len() {
                let ware = stock.rails[(next + tried) % stock.rails.len()];
                let area = footprint(foot, inward, ware.wide + 0.1, ware.deep);
                // A heap of net is walked over: it asks no more room than it did.
                let beside = if is_ware(ware.part) { BESIDE } else { 0.05 };
                let round = ware.wide + 2.0 * beside;
                let room = footprint(foot, inward, round, ware.deep + PASSAGE);
                if laid.bare(room, height, ware.tall, leaves)
                    && laid.free(area, height)
                    && (!is_ware(ware.part) || laid.passes(area, room, height))
                {
                    laid.put(ware, foot, inward, height, (swing(spot) * 0.09) as f32);
                    next += tried + 1;
                    break;
                }
            }
            at += stock.rail_pitch * (1.0 + 0.25 * swing(spot));
        }
    }
}

/// Hung from her deck's edge down her drawn side, along her highest rails there.
fn fenders(laid: &mut Laid, shell: Option<&HullShape>) {
    let Some(shell) = shell else {
        return;
    };
    let layout = laid.layout;
    let bow = span(layout).1;
    for rail in &layout.railings {
        let height = layout.platforms[rail.platform as usize].height;
        if side_rail(layout, rail.from, rail.to, height).is_none() {
            continue;
        }
        let (low, high) = (rail.from.x.min(rail.to.x), rail.from.x.max(rail.to.x));
        let hand = if rail.from.y + rail.to.y >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let pitch = |x: f64| {
            if x > bow - BOW_REACH {
                BOW_PITCH
            } else {
                FENDER_PITCH
            }
        };
        // Whole pitches from her middle, so the rows run on from rail to rail.
        let mut x = (low / FENDER_PITCH).ceil() * FENDER_PITCH;
        while x < high {
            let foot = shell.breadth(x, height - 0.35, hand as i32);
            let belly = shell.breadth(x, height - FENDER_LONG * 0.7, hand as i32);
            if foot.is_finite() && belly.is_finite() {
                let reach = foot.abs().max(belly.abs());
                let ahead = shell.breadth(x + 0.1, height - 0.5, hand as i32);
                let slope = if ahead.is_finite() {
                    (ahead.abs() - foot.abs()) / 0.1
                } else {
                    0.0
                };
                let outward = GVec3::new(-slope as f32, 0.0, hand as f32).normalize();
                let at = axes::point_of(x, height - 0.02, hand * reach);
                laid.placed
                    .push(out_of_reach(FENDER, facing(at, outward, GVec3::Y)));
            }
            x += pitch(x);
        }
    }
}
