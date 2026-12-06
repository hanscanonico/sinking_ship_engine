//! What a 1912 deckhouse wears on her open decks beyond its trim (ADR 0043): the busy boat deck
//! of a liner, from her data's walls alone. On a casing's face the open air sees (`house_trim`'s
//! faces with no room behind: a Titanic's boat-deck houses), a teak door at each end and along a
//! long face, a row of windows WINDOW_PITCH apart (`house_trim`'s), and fire buckets beside a
//! long end's door; on one too low over its deck for windows (a casing standing up through a
//! raised roof), a row of round ports; on every house's face, a deck lamp on its wall over a
//! head's height, and on a passenger ship's (BENCHED) face along her length with deck enough
//! before it, teak benches with a clear way left past them; on a casing's roof, skylights down
//! its middle, mushroom vents at its corners and cowl vents at its ends, clear of her funnels
//! and of what else stands on it. Each stands on the deck before its face (`Dressing::floor`):
//! the one its wall stands on, or a raised roof's round it. Nothing is set where anything of her
//! data stands before it (a box, a boat, a stair, a rail, a ladder, an opening of hers, a door's
//! leaf), nor where no deck of hers lies before it.
//!
//! The pieces are the kit's: `window_frame` and `porthole_outer` (their panes the dark of a
//! room, Finish::Curtained, a window's with a blind drawn part way down behind it, a quad of
//! Finish::Blind), `wood_leaf` shut in the doors' frame (`wood_frame_bar`, `wood_frame_block`,
//! `wood_sill`), `bulkhead_light` (its glass and bulb Finish::DeckLamp), `deck_bench`,
//! `fire_buckets`, `skylight_bay` and `skylight_end`, `mushroom_vent`, `cowl_vent`. The panes,
//! blinds and lamps glow as her lit ports do at night (the client writes their glow,
//! `paints::ports_lit`).
//!
//! Drawn only: the sim reads none of it, and nothing here is in the way of a body: no bench but
//! with CLEAR_WAY left before it, nothing on her rails (her lifebuoys there are the match's), and
//! a roof the open air sees is one nobody stands on (`house_trim::is_roof`).

use crate::axes;
use crate::boat_fittings;
use crate::deck_fittings;
use crate::door_fittings;
use crate::fittings::{facing, stand, stand_scaled, way, Coats, Fittings, Kit};
use crate::house_trim::{self, Face, PortLights};
use crate::paint::Finish;
use crate::port_fittings;
use crate::vent_fittings;
use glam::{Vec2 as GVec2, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;

pub const LEAF: &str = "wood_leaf";
pub const FRAME_BAR: &str = "wood_frame_bar";
pub const FRAME_BLOCK: &str = "wood_frame_block";
pub const SILL: &str = "wood_sill";
pub const LAMP: &str = crate::lamp_fittings::CAGED;
pub const BUCKETS: &str = crate::machinery_fittings::BUCKETS;
const PARTS: [&str; 12] = [
    port_fittings::OUTER,
    port_fittings::WINDOW,
    LEAF,
    FRAME_BAR,
    FRAME_BLOCK,
    SILL,
    LAMP,
    BUCKETS,
    deck_fittings::BENCH,
    deck_fittings::SKYLIGHT_BAY,
    deck_fittings::SKYLIGHT_END,
    vent_fittings::MUSHROOM,
];

/// A casing's door: how wide and high its leaf, how high a wall must be to have one, how long an
/// end face must be for one in its middle, and how long a face along her for one every
/// DOOR_PITCH; how far either way from where it is wanted it may go to find a clear place.
pub const DOOR_WIDE: f64 = 0.85;
pub const DOOR_HIGH: f64 = 2.0;
pub const DOOR_WALL: f64 = 2.25;
pub const DOOR_END: f64 = 2.4;
pub const DOOR_PITCH: f64 = 9.0;
pub const DOOR_SHIFT: f64 = 1.1;

/// How far proud of the wall a shut leaf's back stands: the wooden leaf is modelled behind its
/// hinge's plane, as it lies in a doorway.
pub const LEAF_BACK: f32 = 0.055;

/// How far a casing's window keeps from a door's jamb.
pub const WINDOW_DOOR_GAP: f64 = 0.3;

/// The blind behind a casing's pane: how far proud of the wall (in front of the pane's glass,
/// behind its frame), and how far down the glass it is drawn, at the least and the most (each
/// window's own, by a hash of its place).
pub const BLIND_OUT: f32 = 0.0075;
pub const BLIND_LEAST: f32 = 0.2;
pub const BLIND_MOST: f32 = 0.65;

/// The window frame's glass, across and high (its Dark mesh).
pub const GLASS_WIDE: f32 = 0.55;
pub const GLASS_HIGH: f32 = 0.6;

/// A deck lamp on a house's wall: its middle this high over the deck, or LAMP_UNDER_TOP under
/// the wall's top where that is lower, and none lower than LAMP_LOWEST; one every LAMP_PITCH of
/// a face at least LAMP_FACE long.
pub const LAMP_UP: f64 = 2.2;
pub const LAMP_UNDER_TOP: f64 = 0.3;
pub const LAMP_LOWEST: f64 = 1.95;
pub const LAMP_PITCH: f64 = 5.0;
pub const LAMP_FACE: f64 = 2.0;

/// A bench against a face along her length: the model's length and depth, one every
/// BENCH_PITCH of a face at least BENCH_FACE long, BENCH_END at least from its ends, and the
/// way kept clear before it for a body to pass (a body's radius is 0.4).
pub const BENCH_LONG: f64 = 1.8;
pub const BENCH_DEEP: f64 = 0.55;
pub const BENCH_FACE: f64 = 4.0;
pub const BENCH_PITCH: f64 = 6.0;
pub const BENCH_END: f64 = 1.2;
pub const CLEAR_WAY: f64 = 0.9;

/// The ships whose decks are a passenger's promenade, and have benches: her data's name.
pub const BENCHED: [&str; 4] = ["titanic", "small_titanic", "steamer", "ferry"];

/// Fire buckets on a casing's end face at least BUCKETS_FACE long: so far aside of its middle
/// (its door's), the rack's half length and height.
pub const BUCKETS_FACE: f64 = 5.0;
pub const BUCKETS_ASIDE: f64 = 1.4;
pub const BUCKETS_HALF: f64 = 0.45;
pub const BUCKETS_TOP: f64 = 1.35;

/// How far before a face nothing may stand for a window, a door, a lamp, the buckets.
pub const WINDOW_BEFORE: f64 = 0.8;
pub const DOOR_BEFORE: f64 = 1.0;
pub const LAMP_BEFORE: f64 = 0.35;
pub const BUCKETS_BEFORE: f64 = 0.45;

/// A casing's face too low over its deck for a window (WINDOW_WALL) and at least PORT_WALL high
/// has round ports, the kit's at their own size (PORT_HALF across the rim): their middles
/// PORT_UNDER_TOP under its top, PORT_PITCH apart, PORT_END at least from its ends.
pub const PORT_WALL: f64 = 1.1;
pub const PORT_UNDER_TOP: f64 = 0.45;
pub const PORT_PITCH: f64 = 1.4;
pub const PORT_END: f64 = 0.6;
pub const PORT_HALF: f64 = 0.21;

/// How far over the deck her wall stands on a raised roof round it may lie, to be the deck
/// before its face.
pub const RAISED_MOST: f64 = 1.5;

/// How near a face's ends nothing is set.
pub const FACE_END: f64 = 0.4;

/// A roof dressed: its narrower side at least; how far in from its edges and how far clear of
/// what stands on it anything set on it keeps.
pub const ROOF_NARROWEST: f64 = 1.8;
pub const ROOF_EDGE: f64 = 0.35;
pub const ROOF_CLEAR: f64 = 0.3;

/// A roof's skylights: so many bays of the kit's (1 m each) between two ends, one every
/// SKYLIGHT_PITCH of the roof's length left between its cowls.
pub const SKYLIGHT_BAYS: usize = 2;
pub const SKYLIGHT_PITCH: f64 = 7.0;

/// How far from where a skylight is wanted it is looked for, in turn, where something stands
/// there.
pub const SKYLIGHT_SHIFTS: [f64; 7] = [0.0, 1.5, -1.5, 3.0, -3.0, 4.5, -4.5];

/// A roof's cowl vents: at its ends where it is COWL_ROOF long, the kit's cowl at COWL_SCALE of
/// its size, its mouth to her bow; and a mushroom vent (the kit's size) at each corner.
pub const COWL_ROOF: f64 = 5.0;
pub const COWL_SCALE: f32 = 0.6;
pub const MUSHROOM_HALF: f64 = 0.37;

/// What one face of a house is dressed with, each by where along the face it stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dressing {
    pub doors: Vec<f64>,
    pub windows: Vec<f64>,
    pub lamps: Vec<f64>,
    pub benches: Vec<f64>,
    pub buckets: Vec<f64>,
    /// Round ports where a casing's face stands too low over its deck for a window.
    pub ports: Vec<f64>,
    /// The deck before the face, which the pieces stand on and are set over: her deck the wall
    /// stands on, or a raised roof's round a casing standing up through it.
    pub floor: f64,
    /// The lamps' and the ports' middles over the floor.
    pub lamp_up: f64,
    pub port_up: f64,
}

/// Whether a wall's faces and roof are a house's to dress: not a boat (BoatFittings draws it),
/// nor a named piece of her gear (a crane's house, a wheel's stand).
pub fn dressed(layout: &ShipLayout, wall: &ShipBlocker) -> bool {
    wall.name.is_empty() && !boat_fittings::is_boat(layout, wall)
}

/// How one face of a house is dressed (`Dressing`), its port lights and windows given
/// (`house_trim::ports_in` with `house_trim::windows`), clear of what stands before it and of
/// the leaves given (each with the height it lies at). A casing's face has doors, windows and
/// fire buckets as well as lamps and benches; a house's with a room behind has her data's.
pub fn dressing(
    layout: &ShipLayout,
    face: &Face,
    lights: &[f64],
    indoors: &dyn Fn(GVec3) -> bool,
    leaves: &[(Rect2, f64)],
) -> Dressing {
    let mut dressing = Dressing::default();
    if !dressed(layout, &face.wall) {
        return dressing;
    }
    let Some(before) = Before::of(layout, face, indoors, leaves) else {
        return dressing;
    };
    dressing.floor = before.floor;
    let high = face.wall.top - before.floor;
    let length = face.to - face.from;
    let middle = (face.from + face.to) * 0.5;
    let mut taken: Vec<(f64, f64)> = lights
        .iter()
        .map(|&at| {
            (
                at - port_fittings::WIDE as f64 * 0.5,
                at + port_fittings::WIDE as f64 * 0.5,
            )
        })
        .collect();
    let free =
        |taken: &[(f64, f64)], from: f64, to: f64| taken.iter().all(|&(a, b)| b <= from || a >= to);

    if !face.room && high >= DOOR_WALL {
        // Doors first: an end's in its middle, a long side's every DOOR_PITCH.
        let wanted: Vec<f64> = if !face.along_x {
            if length >= DOOR_END {
                vec![middle]
            } else {
                Vec::new()
            }
        } else {
            let count = (length / DOOR_PITCH).floor() as usize;
            (0..count)
                .map(|index| face.from + length * (index as f64 + 0.5) / count as f64)
                .collect()
        };
        for at in wanted {
            for shift in [0.0, DOOR_SHIFT, -DOOR_SHIFT] {
                let at = at + shift;
                let (from, to) = (at - DOOR_WIDE * 0.5 - 0.1, at + DOOR_WIDE * 0.5 + 0.1);
                if from > face.from + FACE_END
                    && to < face.to - FACE_END
                    && free(&taken, from, to)
                    && before.clear(from, to, 0.0, DOOR_HIGH + 0.1, DOOR_BEFORE)
                {
                    dressing.doors.push(at);
                    taken.push((from - WINDOW_DOOR_GAP, to + WINDOW_DOOR_GAP));
                    break;
                }
            }
        }

        // Fire buckets beside an end's door.
        if !face.along_x && length >= BUCKETS_FACE {
            for aside in [BUCKETS_ASIDE, -BUCKETS_ASIDE] {
                let at = middle + aside;
                let (from, to) = (at - BUCKETS_HALF, at + BUCKETS_HALF);
                if from > face.from + FACE_END
                    && to < face.to - FACE_END
                    && free(&taken, from, to)
                    && before.clear(from, to, 0.0, BUCKETS_TOP, BUCKETS_BEFORE)
                {
                    dressing.buckets.push(at);
                    taken.push((from - 0.1, to + 0.1));
                    break;
                }
            }
        }

        // Windows, at house_trim's pitch, where nothing stands before them.
        if high >= house_trim::WINDOW_WALL {
            let half = port_fittings::WIDE as f64 * 0.5;
            let top = house_trim::WINDOW_UP + port_fittings::HIGH as f64 * 0.5;
            for at in pitched(face) {
                if free(&taken, at - half, at + half)
                    && before.clear(at - half - 0.05, at + half + 0.05, 0.0, top, WINDOW_BEFORE)
                {
                    dressing.windows.push(at);
                }
            }
            taken.extend(dressing.windows.iter().map(|&at| (at - half, at + half)));
        }
    }

    // A casing's face too low over its deck for a window (one standing up through a raised
    // roof) has a row of round ports under its top.
    if !face.room && (PORT_WALL..house_trim::WINDOW_WALL).contains(&high) {
        let port_up = high - PORT_UNDER_TOP;
        dressing.port_up = port_up;
        let room = length - 2.0 * PORT_END;
        if room >= 0.0 {
            let count = (room / PORT_PITCH).floor() as usize + 1;
            let first = middle - (count - 1) as f64 * PORT_PITCH * 0.5;
            for index in 0..count {
                let at = first + index as f64 * PORT_PITCH;
                let (from, to) = (at - PORT_HALF, at + PORT_HALF);
                if free(&taken, from, to)
                    && before.clear(
                        from - 0.05,
                        to + 0.05,
                        0.0,
                        port_up + PORT_HALF,
                        WINDOW_BEFORE,
                    )
                {
                    dressing.ports.push(at);
                }
            }
        }
    }

    // A lamp every LAMP_PITCH, over a head's height: over a door or a window as it comes.
    let lamp_up = LAMP_UP.min(high - LAMP_UNDER_TOP);
    dressing.lamp_up = lamp_up;
    if lamp_up >= LAMP_LOWEST && length >= LAMP_FACE {
        let count = ((length / LAMP_PITCH).round() as usize).max(1);
        for index in 0..count {
            let at = face.from + length * (index as f64 + 0.5) / count as f64;
            if before.clear(
                at - 0.12,
                at + 0.12,
                lamp_up - 0.15,
                lamp_up + 0.15,
                LAMP_BEFORE,
            ) {
                dressing.lamps.push(at);
            }
        }
    }

    // Benches along her length, against a face with deck enough before it to pass them by;
    // clear of its doors and its door leaves, under its windows as they come.
    let benched = BENCHED.contains(&layout.resource_name.as_str());
    if benched && face.along_x && length >= BENCH_FACE {
        let doors: Vec<(f64, f64)> = dressing
            .doors
            .iter()
            .map(|&at| (at - DOOR_WIDE * 0.5 - 0.5, at + DOOR_WIDE * 0.5 + 0.5))
            .collect();
        let room = length - 2.0 * BENCH_END;
        if room >= 0.0 {
            let count = (room / BENCH_PITCH).floor() as usize + 1;
            let first = middle - (count - 1) as f64 * BENCH_PITCH * 0.5;
            for index in 0..count {
                let at = first + index as f64 * BENCH_PITCH;
                let (from, to) = (at - BENCH_LONG * 0.5 - 0.05, at + BENCH_LONG * 0.5 + 0.05);
                if free(&doors, from, to)
                    && before.clear(from, to, 0.0, 1.0, BENCH_DEEP + CLEAR_WAY)
                {
                    dressing.benches.push(at);
                }
            }
        }
    }
    dressing
}

/// Where along a face its windows would stand at house_trim's pitch, centred on it, the
/// outermost no nearer its ends than WINDOW_END.
fn pitched(face: &Face) -> Vec<f64> {
    let room = face.to - face.from - 2.0 * house_trim::WINDOW_END;
    if room < 0.0 {
        return Vec::new();
    }
    let pitch = house_trim::WINDOW_PITCH;
    let count = (room / pitch).floor() as usize + 1;
    let first = (face.from + face.to) * 0.5 - (count - 1) as f64 * pitch * 0.5;
    (0..count)
        .map(|index| first + index as f64 * pitch)
        .collect()
}

/// What stands before a face, out to the farthest anything set on it asks to be clear.
struct Before<'a> {
    face: &'a Face,
    /// The deck before it (`Dressing::floor`).
    floor: f64,
    /// The plan and heights of her boxes and cylinders near it, but its own wall.
    solids: Vec<(Rect2, f64, f64)>,
    /// Her stairs near it: plan, lowest, highest.
    ramps: Vec<(Rect2, f64, f64)>,
    /// Her rails and ladders on its deck near it.
    rails: Vec<(Vec2, Vec2)>,
    /// Her decks at its foot near it.
    decks: Vec<Rect2>,
    /// Her openings in it: along it from, to; low, high.
    openings: Vec<[f64; 4]>,
    leaves: Vec<Rect2>,
    indoors: &'a dyn Fn(GVec3) -> bool,
}

/// The farthest before a face anything set on it asks to be clear.
const REACH: f64 = BENCH_DEEP + CLEAR_WAY + 0.1;

impl<'a> Before<'a> {
    fn of(
        layout: &'a ShipLayout,
        face: &'a Face,
        indoors: &'a dyn Fn(GVec3) -> bool,
        leaves: &[(Rect2, f64)],
    ) -> Option<Before<'a>> {
        let foot = face.wall.bottom;
        let near = strip(face, face.from - 0.5, face.to + 0.5, REACH + 0.5);

        // Her deck before its middle: the one its wall stands on, or the highest of a raised
        // roof's it stands up through.
        let middle = (face.from + face.to) * 0.5;
        let out = face.plane + face.side as f64 * 0.3;
        let point = if face.along_x {
            Vec2::new(middle, out)
        } else {
            Vec2::new(out, middle)
        };
        let floor = layout
            .platforms
            .iter()
            .filter(|p| {
                p.height > foot - 0.05
                    && p.height < foot + RAISED_MOST
                    && p.area.grow(0.01).has_point(point)
            })
            .map(|p| p.height)
            .fold(f64::NAN, f64::max);
        if floor.is_nan() {
            return None;
        }
        let solids = layout
            .blockers
            .iter()
            .filter(|b| {
                !(b.area == face.wall.area
                    && b.bottom == face.wall.bottom
                    && b.top == face.wall.top)
            })
            .map(|b| (plan(b), b.bottom, b.top))
            .filter(|(area, _, top)| *top > floor + 0.02 && area.intersects(near, false))
            .collect();
        let ramps = layout
            .ramps
            .iter()
            .map(|r| {
                (
                    r.area,
                    r.start_height.min(r.end_height),
                    r.start_height.max(r.end_height),
                )
            })
            .filter(|(area, _, high)| *high > floor - 0.5 && area.intersects(near, false))
            .collect();
        let on_deck = |platform: i32| {
            layout
                .platforms
                .get(platform as usize)
                .is_some_and(|p| (p.height - floor).abs() < 0.1)
        };
        let rails = layout
            .railings
            .iter()
            .filter(|r| on_deck(r.platform))
            .map(|r| (r.from, r.to))
            .chain(
                layout
                    .ladders
                    .iter()
                    .filter(|l| on_deck(l.platform))
                    .map(|l| (l.from, l.to)),
            )
            .filter(|&(a, b)| near.intersects(Rect2::from_xywh(a.x, a.y, 0.0, 0.0).expand(b), true))
            .collect();
        let decks = layout
            .platforms
            .iter()
            .filter(|p| (p.height - floor).abs() < 0.05 && p.area.intersects(near, false))
            .map(|p| p.area)
            .collect();
        let mut openings = Vec::new();
        if let Some(structure) = &layout.structure {
            let across = if face.along_x { 2 } else { 0 };
            for opening in &structure.openings {
                if opening.facing() != across {
                    continue;
                }
                let (plane, at, wide) = if face.along_x {
                    (opening.centre.z, opening.centre.x, opening.size.x)
                } else {
                    (opening.centre.x, opening.centre.z, opening.size.z)
                };
                if (plane - face.plane).abs() > house_trim::PORT_REACH {
                    continue;
                }
                let low = opening.centre.y - opening.size.y * 0.5 - floor;
                let high = opening.centre.y + opening.size.y * 0.5 - floor;
                if high < 0.0 || low > face.wall.top - floor {
                    continue;
                }
                openings.push([at - wide * 0.5, at + wide * 0.5, low, high]);
            }
        }
        let leaves = leaves
            .iter()
            .filter(|(leaf, at)| (at - floor).abs() < 0.3 && leaf.intersects(near, false))
            .map(|(leaf, _)| *leaf)
            .collect();
        Some(Before {
            face,
            floor,
            solids,
            ramps,
            rails,
            decks,
            openings,
            leaves,
            indoors,
        })
    }

    /// Whether a piece over a stretch of the face, between two heights over its foot, may stand
    /// there with nothing of hers so far before it: her deck under it all, the open air before
    /// it, none of her boxes, stairs, rails, ladders, leaves or openings in its way.
    fn clear(&self, from: f64, to: f64, low: f64, high: f64, deep: f64) -> bool {
        let face = self.face;
        let ahead = strip(face, from, to, deep);
        let (bottom, top) = (self.floor + low, self.floor + high);
        let under = |along: f64, out: f64| {
            let point = if face.along_x {
                Vec2::new(along, face.plane + face.side as f64 * out)
            } else {
                Vec2::new(face.plane + face.side as f64 * out, along)
            };
            self.decks
                .iter()
                .any(|deck| deck.grow(0.01).has_point(point))
        };
        let out = deep.max(0.3);
        let middle = (from + to) * 0.5;
        if ![from, middle, to]
            .iter()
            .all(|&along| under(along, 0.1) && under(along, out - 0.05))
        {
            return false;
        }
        let probe = if face.along_x {
            axes::point_of(
                middle,
                self.floor + 1.0,
                face.plane + face.side as f64 * 0.3,
            )
        } else {
            axes::point_of(
                face.plane + face.side as f64 * 0.3,
                self.floor + 1.0,
                middle,
            )
        };
        if (self.indoors)(probe) {
            return false;
        }
        let solid = self
            .solids
            .iter()
            .any(|&(area, b, t)| b < top && t > bottom + 0.02 && area.intersects(ahead, false));
        let stair = self
            .ramps
            .iter()
            .any(|&(area, b, t)| b < top && t > bottom - 0.5 && area.intersects(ahead, false));
        let rail = self.rails.iter().any(|&(a, b)| crosses(ahead, a, b));
        let leaf = self.leaves.iter().any(|leaf| leaf.intersects(ahead, false));
        let opening = self
            .openings
            .iter()
            .any(|&[a, b, l, h]| b > from - 0.1 && a < to + 0.1 && h > low && l < high);
        !(solid || stair || rail || leaf || opening)
    }
}

/// A box's or a cylinder's plan.
fn plan(blocker: &ShipBlocker) -> Rect2 {
    if blocker.shape == BlockerShape::Cylinder {
        let r = blocker.radius;
        Rect2::from_xywh(blocker.centre.x - r, blocker.centre.y - r, 2.0 * r, 2.0 * r)
    } else {
        blocker.area
    }
}

/// The plan of a stretch of a face and so far before it.
fn strip(face: &Face, from: f64, to: f64, deep: f64) -> Rect2 {
    let near = face.plane;
    let far = face.plane + face.side as f64 * deep;
    let (low, high) = (near.min(far), near.max(far));
    if face.along_x {
        Rect2::from_xywh(from, low, to - from, high - low)
    } else {
        Rect2::from_xywh(low, from, high - low, to - from)
    }
}

/// Whether a line of her plan from a to b crosses a rectangle (sampled finely enough for a
/// rail or a ladder against a piece's plan).
fn crosses(area: Rect2, a: Vec2, b: Vec2) -> bool {
    let steps = ((a.distance_to(b) / 0.1).ceil() as usize).max(1);
    (0..=steps).any(|step| area.has_point(a.lerp(b, step as f64 / steps as f64)))
}

/// What one roof is dressed with: the skylights' middles and the way along them, the cowls' and
/// the mushroom vents' feet, in her plan; its top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoofDressing {
    pub top: f64,
    pub along: Vec2,
    pub skylights: Vec<Vec2>,
    pub cowls: Vec<Vec2>,
    pub mushrooms: Vec<Vec2>,
}

/// How a casing's roof the open air sees is dressed (`house_trim::is_roof`): clear of whatever
/// of hers stands on it or through it.
pub fn roof(
    layout: &ShipLayout,
    wall: &ShipBlocker,
    indoors: &dyn Fn(GVec3) -> bool,
) -> Option<RoofDressing> {
    if !dressed(layout, wall) || !house_trim::is_roof(layout, wall, indoors) {
        return None;
    }
    let area = wall.area;
    if area.size.x.min(area.size.y) < ROOF_NARROWEST {
        return None;
    }
    let top = wall.top + house_trim::ROOF_THICK as f64;
    let on: Vec<Rect2> = layout
        .blockers
        .iter()
        .filter(|b| !std::ptr::eq(*b, wall) && b.top > top && b.bottom < top + 2.0)
        .map(plan)
        .filter(|p| p.intersects(area, false))
        .map(|p| p.grow(ROOF_CLEAR))
        .collect();
    let inside = area.grow(-ROOF_EDGE);
    let mut taken: Vec<Rect2> = Vec::new();
    let mut clear = |piece: Rect2| {
        let free =
            inside.encloses(piece) && on.iter().chain(&taken).all(|o| !o.intersects(piece, false));
        if free {
            taken.push(piece.grow(ROOF_CLEAR));
        }
        free
    };
    let along_x = area.size.x >= area.size.y;
    let along = if along_x {
        Vec2::new(1.0, 0.0)
    } else {
        Vec2::new(0.0, 1.0)
    };
    let across = Vec2::new(along.y, along.x);
    let (long, wide) = if along_x {
        (area.size.x, area.size.y)
    } else {
        (area.size.y, area.size.x)
    };
    let middle = area.get_center();
    let square = |at: Vec2, half_long: f64, half_wide: f64| {
        let half = along * half_long + across * half_wide;
        Rect2::from_xywh(at.x - half.x, at.y - half.y, 2.0 * half.x, 2.0 * half.y)
    };
    let mut dressing = RoofDressing {
        top,
        along,
        ..RoofDressing::default()
    };

    // Skylights down its middle, between its ends, each where it is wanted or as near as
    // it is clear.
    let sky_long = SKYLIGHT_BAYS as f64 * deck_fittings::SKYLIGHT_BOX.x as f64
        + 2.0 * deck_fittings::END_BOX.x as f64;
    let sky_wide = deck_fittings::SKYLIGHT_BOX.y as f64;
    let ends = MUSHROOM_HALF * 2.0 + 0.2;
    let room = long - 2.0 * ROOF_EDGE - 2.0 * ends;
    if room >= sky_long && wide - 2.0 * ROOF_EDGE >= sky_wide + 0.2 {
        let count = ((room / SKYLIGHT_PITCH).floor() as usize).max(1);
        let reach = (room - sky_long) * 0.5;
        for index in 0..count {
            let wanted = room * ((index as f64 + 0.5) / count as f64 - 0.5);
            for shift in SKYLIGHT_SHIFTS {
                let offset = wanted + shift;
                if offset.abs() > reach + 1e-9 {
                    continue;
                }
                let at = middle + along * offset;
                if clear(square(at, sky_long * 0.5, sky_wide * 0.5)) {
                    dressing.skylights.push(at);
                    break;
                }
            }
        }
    }

    // A mushroom vent at each corner.
    let corner = MUSHROOM_HALF + 0.05;
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let at = middle
            + along * (a * (long * 0.5 - ROOF_EDGE - corner))
            + across * (b * (wide * 0.5 - ROOF_EDGE - corner));
        if clear(square(at, MUSHROOM_HALF, MUSHROOM_HALF)) {
            dressing.mushrooms.push(at);
        }
    }

    // A cowl at each end of a long roof, between its corners' mushrooms.
    let cowl_half = 0.55 * COWL_SCALE as f64;
    if long >= COWL_ROOF {
        let reach = long * 0.5 - ROOF_EDGE - cowl_half - 0.05;
        for end in [-1.0, 1.0] {
            let at = middle + along * (end * reach);
            if clear(square(at, cowl_half, cowl_half)) {
                dressing.cowls.push(at);
            }
        }
    }
    Some(dressing)
}

/// A 32-bit hash of a few numbers (FNV-1a over their bits): a window's own blind.
fn hash(values: &[u64]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for value in values {
        for byte in value.to_le_bytes() {
            hash ^= byte as u32;
            hash = hash.wrapping_mul(0x0100_0193);
        }
    }
    hash
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

/// Every house of hers on her open decks dressed (`dressing`, `roof`).
pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let Some(indoors) = fittings.indoors() else {
        return;
    };
    let layout = fittings.layout();
    let lights = PortLights::new(layout.structure.as_deref());
    let leaves: Vec<(Rect2, f64)> = fittings
        .leaves()
        .iter()
        .copied()
        .zip(fittings.leaves_at().iter().copied())
        .collect();
    for (index, wall) in layout.blockers.iter().enumerate() {
        if !dressed(layout, wall) {
            continue;
        }
        for face in house_trim::faces(wall, Some(&*indoors)) {
            let mut lit = house_trim::ports_in(&face, &lights);
            lit.extend(house_trim::windows(&face, &lit));
            let dressing = dressing(layout, &face, &lit, &*indoors, &leaves);
            set_face(fittings, &face, &dressing, index);
        }
        if let Some(roof) = roof(layout, wall, &*indoors) {
            set_roof(fittings, &roof);
        }
    }
}

/// A face's dressing set down.
fn set_face(fittings: &mut Fittings, face: &Face, dressing: &Dressing, index: usize) {
    let foot = dressing.floor;
    let outward = if face.along_x {
        GVec3::Z * face.side as f32
    } else {
        GVec3::X * face.side as f32
    };
    let across = GVec3::Y.cross(outward);
    let on = |along: f64, up: f64| -> GVec3 {
        if face.along_x {
            axes::point_of(along, foot + up, face.plane)
        } else {
            axes::point_of(face.plane, foot + up, along)
        }
    };
    let proud = port_fittings::PROUD;

    for &at in &dressing.doors {
        let middle = on(at, 0.0);
        let half = across * (DOOR_WIDE as f32 * 0.5);
        let (from, to) = (
            middle - half + outward * proud,
            middle + half + outward * proud,
        );
        door_fittings::wooden(
            fittings,
            from,
            to,
            across,
            outward,
            GVec3::Y,
            DOOR_WIDE as f32,
            DOOR_HIGH as f32,
            false,
        );
        let scale = GVec3::new(
            DOOR_WIDE as f32 / door_fittings::WIDE,
            1.0,
            DOOR_HIGH as f32 / door_fittings::HIGH,
        );
        fittings.add(
            LEAF,
            stand_scaled(
                middle - half + outward * LEAF_BACK,
                across,
                outward,
                GVec3::Y,
                scale,
            ),
            false,
        );
    }

    let up = house_trim::WINDOW_UP;
    for (count, &at) in dressing.windows.iter().enumerate() {
        let middle = on(at, up) + outward * proud;
        fittings.add_coated(
            port_fittings::WINDOW,
            stand(middle, across, outward, GVec3::Y),
            false,
            Coats {
                glazed: Some(Finish::Curtained),
                ..Coats::default()
            },
        );
        // Its blind, drawn part way down behind the glass: each window's own.
        let share = hash(&[
            index as u64,
            face.side as u64,
            face.along_x as u64,
            count as u64,
        ]) as f32
            / u32::MAX as f32;
        let down = GLASS_HIGH * (BLIND_LEAST + (BLIND_MOST - BLIND_LEAST) * share);
        let glass = middle + outward * (BLIND_OUT - proud);
        let half = across * (GLASS_WIDE * 0.5);
        let top = GVec3::Y * (GLASS_HIGH * 0.5);
        let bottom = top - GVec3::Y * down;
        fittings.add_quad(
            [
                glass - half + top,
                glass + half + top,
                glass + half + bottom,
                glass - half + bottom,
            ],
            [
                GVec2::new(0.0, 0.0),
                GVec2::new(GLASS_WIDE, 0.0),
                GVec2::new(GLASS_WIDE, down),
                GVec2::new(0.0, down),
            ],
            outward,
            false,
            Finish::Blind,
        );
    }

    for &at in &dressing.ports {
        fittings.add_coated(
            port_fittings::OUTER,
            stand(
                on(at, dressing.port_up) + outward * proud,
                across,
                outward,
                GVec3::Y,
            ),
            false,
            Coats {
                glazed: Some(Finish::Curtained),
                ..Coats::default()
            },
        );
    }

    for &at in &dressing.lamps {
        fittings.add_coated(
            LAMP,
            facing(
                on(at, dressing.lamp_up) + outward * proud,
                outward,
                GVec3::Y,
            ),
            false,
            Coats::recoated(&[
                (Finish::Glow, Finish::DeckLamp),
                (Finish::Glass, Finish::DeckLamp),
            ]),
        );
    }

    let bench_out = (BENCH_DEEP * 0.5) as f32 + house_trim::COAMING_PROUD + 0.02;
    for &at in &dressing.benches {
        fittings.add(
            deck_fittings::BENCH,
            stand(on(at, 0.0) + outward * bench_out, across, outward, GVec3::Y),
            false,
        );
    }

    for &at in &dressing.buckets {
        fittings.add(
            BUCKETS,
            stand(on(at, 0.0) + outward * proud, across, outward, GVec3::Y),
            false,
        );
    }
}

/// A roof's dressing set down: skylights as DeckFittings lays them, the vents as VentFittings
/// stands them.
fn set_roof(fittings: &mut Fittings, roof: &RoofDressing) {
    let top = roof.top;
    let outward = Vec2::new(roof.along.y, -roof.along.x);
    let along = roof.along;
    let end = deck_fittings::END_BOX.x as f64;
    let bay = deck_fittings::SKYLIGHT_BOX.x as f64;
    let length = SKYLIGHT_BAYS as f64 * bay + 2.0 * end;
    let put = |fittings: &mut Fittings, part: &'static str, at: Vec2| {
        let foot = axes::point_of(at.x, top, at.y);
        let across = Vec2::new(-outward.y, outward.x);
        fittings.add(
            part,
            stand(foot, way(across), way(outward), GVec3::Y),
            false,
        );
    };
    for &middle in &roof.skylights {
        for index in 0..SKYLIGHT_BAYS {
            let offset = -length * 0.5 + end + bay * (index as f64 + 0.5);
            put(
                fittings,
                deck_fittings::SKYLIGHT_BAY,
                middle + along * offset,
            );
        }
        for side in [-1.0, 1.0] {
            put(
                fittings,
                deck_fittings::SKYLIGHT_END,
                middle + along * (side * (length - end) * 0.5),
            );
        }
    }
    let bow = axes::BOW;
    let starboard = axes::STARBOARD;
    for &at in &roof.mushrooms {
        let foot = axes::point_of(at.x, top, at.y);
        fittings.add(
            vent_fittings::MUSHROOM,
            stand(foot, starboard, bow, GVec3::Y),
            false,
        );
    }
    if fittings.kit().has(vent_fittings::COWL) {
        for &at in &roof.cowls {
            let foot = axes::point_of(at.x, top, at.y);
            fittings.add(
                vent_fittings::COWL,
                stand_scaled(foot, starboard, bow, GVec3::Y, GVec3::ONE * COWL_SCALE),
                false,
            );
        }
    }
}
