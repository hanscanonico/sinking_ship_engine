//! A ferry's vehicle deck dressed (the Godot game's VehicleDeck), in the models of
//! tools/models/holds.py (Unity's `VehicleFittings`): down its length the yellow lines of its
//! lanes, LANE apart from its middle and LINE_OFF_WALL and more off its sides, broken round
//! every stair up from it or down through it, which is kept clear inside a yellow box, and round
//! everything standing on it; a lashing point LASHING_OFF either side of a line every
//! LASHING_SPAN; up each of its sides along her a stiffener every STIFFENER_PITCH and a fire
//! hose box every FIRE_HOSE_SPACING, clear of her stairs; and on a side long enough NO SMOKING
//! NOTICE_IN from either end and amidships that no passenger is to stay on it at sea. All of it
//! flat: paint on the deck, the rest no deeper on the wall than a wall fitting. A notice is the
//! model's blank enamel plate in its red rim, drawn to its words, and its words are lettered on
//! it from the SignFont in the language played (`Kit::said`), as her door signs are
//! (CorridorFittings).
//!
//! Ported against Unity's: a placed part's room is held by its index in her layout;
//! `placements` takes the sorting indoors or out it reads (Unity's made its own).

use crate::axes;
use crate::fittings::{stand_scaled, way, Fittings, Kit};
use crate::hold_fittings;
use crate::lettering;
use crate::machinery;
use crate::paint::Finish;
use crate::room_kind::RoomKind;
use crate::room_sides::{self, Side};
use crate::sign_font::SignFont;
use glam::{Mat4, Vec2 as GVec2, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub const LINE: &str = "lane_line";
pub(crate) const LASHING: &str = "lashing_point";
pub(crate) const STIFFENER: &str = "stiffener";
pub(crate) const HOSE_BOX: &str = "hose_box";
/// The two notices, as placed: each drawn as the blank NOTICE_PLATE, lettered.
pub const NO_SMOKING: &str = "notice_smoking";
pub const AT_SEA: &str = "notice_at_sea";

/// A notice's blank enamel plate in its red rim (tools/models/holds.py).
pub(crate) const NOTICE_PLATE: &str = "notice_plate";

const PARTS: [&str; 5] = [LINE, LASHING, STIFFENER, HOSE_BOX, NOTICE_PLATE];

/// A lane's breadth, a line's width, how far its lines stay off the walls (VehicleDeck.LANE,
/// LINE, LINE_OFF_WALL).
pub(crate) const LANE: f64 = 2.7;
pub(crate) const LINE_WIDTH: f64 = 0.1;
pub(crate) const LINE_OFF_WALL: f64 = 0.9;

/// How far round a stair its keep-clear box runs; how far apart a line is tried; the shortest
/// drawn.
pub(crate) const KEEP_CLEAR: f64 = 0.4;
pub const STEP: f64 = 0.2;
pub(crate) const SHORTEST: f64 = 0.6;

/// A lashing point every LASHING_SPAN along a line, LASHING_OFF either side of it.
pub(crate) const LASHING_SPAN: f64 = 2.4;
pub(crate) const LASHING_OFF: f64 = 0.45;

/// Stiffeners apart, a fire hose box every so far at most and its middle's height, the
/// notices' height and how far in from a side's ends.
pub(crate) const STIFFENER_PITCH: f64 = 0.75;
pub(crate) const FIRE_HOSE_SPACING: f64 = 12.0;
pub(crate) const FIRE_HOSE_FOOT: f64 = 1.35 - 0.375;
pub(crate) const NOTICE_HEIGHT: f64 = 2.4;
pub(crate) const NOTICE_IN: f64 = 4.0;

/// A notice stands this far off its wall, in front of its stiffeners.
pub(crate) const NOTICE_OFF: f64 = 0.075;

/// What each notice says, in English (`Kit::said` says it in the language played), lettered in
/// capitals.
pub(crate) const NO_SMOKING_WORDS: &str = "No smoking";
pub(crate) const AT_SEA_WORDS: &str = "Passengers must not remain on the car deck at sea";

/// A notice's capitals' height, and how long a line of it runs at most before the next begins,
/// in metres.
pub(crate) const NO_SMOKING_CAPITAL: f32 = 0.16;
pub(crate) const AT_SEA_CAPITAL: f32 = 0.08;
pub(crate) const NOTICE_LINE: f32 = 2.1;

/// The enamel plate of the notice_plate model inside its rim (tools/models/holds.py): its width
/// and height, the margin round its letters across and up, how far its face stands out of its
/// pivot, and its lines apart as a share of their capitals.
pub const PLATE: GVec2 = GVec2::new(1.0, 0.3);
pub(crate) const PLATE_ACROSS: f32 = 0.08;
pub(crate) const PLATE_UP: f32 = 0.06;
pub(crate) const PLATE_FACE: f32 = 0.014;
pub(crate) const LEADING: f32 = 1.6;

/// How far the letters stand off the enamel.
pub const INK: f32 = 0.0015;

/// One part set down: which, where, and the room (by index) it dresses.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub room: usize,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let layout = fittings.layout();
    let placed = {
        let indoors = fittings.indoors();
        let sorting = indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool);
        placements(layout, fittings.survey().kinds(), sorting)
    };
    let kit = fittings.kit();
    let font = kit.letters().filter(|font| !font.is_empty());
    for placed in placed {
        let room = &layout.rooms[placed.room];
        let middle = room.area.get_center();
        let inside = fittings.inside(axes::point_of(middle.x, room.floor_height + 1.0, middle.y));
        if placed.part == NO_SMOKING || placed.part == AT_SEA {
            if let Some(font) = font {
                notice(fittings, kit, font, &placed, inside);
            }
            continue;
        }
        fittings.add(placed.part, placed.place, inside);
    }
}

/// The lines a notice is lettered in, in capitals of the language played: as many words to a
/// line as run no longer than NOTICE_LINE.
pub fn lines(font: &SignFont, words: &str, capital: f32) -> Vec<String> {
    let em = capital / font.capital();
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in words.to_uppercase().split(' ') {
        let longer = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && font.width(&longer) * em > NOTICE_LINE {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = longer;
        }
    }
    lines.push(line);
    lines
}

/// A notice: its plate drawn to its words, its words lettered on it, NO SMOKING in red.
fn notice(fittings: &mut Fittings, kit: &dyn Kit, font: &SignFont, placed: &Placed, inside: bool) {
    let smoking = placed.part == NO_SMOKING;
    let capital = if smoking {
        NO_SMOKING_CAPITAL
    } else {
        AT_SEA_CAPITAL
    };
    let em = capital / font.capital();
    let words = kit.said(if smoking {
        NO_SMOKING_WORDS
    } else {
        AT_SEA_WORDS
    });
    let lines = lines(font, &words, capital);
    let widest = lines
        .iter()
        .map(|line| font.width(line) * em)
        .fold(0.0f32, f32::max);
    let wide = widest + 2.0 * PLATE_ACROSS;
    let high = lines.len() as f32 * capital * LEADING - capital * (LEADING - 1.0) + 2.0 * PLATE_UP;
    let place = placed.place * Mat4::from_scale(GVec3::new(wide / PLATE.x, high / PLATE.y, 1.0));
    fittings.add(NOTICE_PLATE, place, inside);
    let across = placed.place.x_axis.truncate().normalize();
    let normal = -placed.place.z_axis.truncate().normalize();
    let centre = placed.place.w_axis.truncate() + normal * (PLATE_FACE + INK);
    let finish = if smoking {
        Finish::RedLetters
    } else {
        Finish::Letters
    };
    for (index, line) in lines.iter().enumerate() {
        let up = ((lines.len() - 1) as f32 * 0.5 - index as f32) * capital * LEADING;
        lettering::line(
            font,
            line,
            centre + GVec3::Y * up,
            across,
            normal,
            em,
            |quad| fittings.add_quad(quad.corners, quad.uvs, quad.normal, inside, finish),
        );
    }
}

/// Every part a layout's vehicle decks are dressed in, each with its place, sorting indoors or
/// out by the sorting given (C1's `ShipDrawing::indoors`).
pub fn placements(
    layout: &ShipLayout,
    kinds: &[RoomKind],
    indoors: Option<&dyn Fn(GVec3) -> bool>,
) -> Vec<Placed> {
    let mut placed = Vec::new();
    for (index, room) in layout.rooms.iter().enumerate() {
        if kinds[index] != RoomKind::Vehicle {
            continue;
        }
        let stairs = stairs_of(layout, room);
        for z in lane_lines(room) {
            let from = Vec2::new(room.area.position.x + LINE_OFF_WALL, z);
            let to = Vec2::new(room.area.end().x - LINE_OFF_WALL, z);
            for (a, b) in runs(layout, room, &stairs, from, to) {
                paint(&mut placed, room, index, a, b);
                lashings(layout, &mut placed, room, index, &stairs, a, b);
            }
        }
        for which in 0..stairs.len() {
            keep_clear_box(layout, &mut placed, room, index, &stairs, which);
        }
        for side in room_sides::of(layout, room, index, indoors) {
            // Its sides along her are her sides.
            if side.length() < 2.0 || side.outward.y == 0.0 {
                continue;
            }
            for (from, to) in side.clear_of_stairs(
                layout,
                side.from + 0.3,
                side.to - 0.3,
                room_sides::HEADROOM,
                1.0,
            ) {
                stiffeners(layout, &mut placed, room, index, &side, from, to);
                let hoses = ((to - from) / FIRE_HOSE_SPACING).floor() as i32;
                for hose in 0..hoses {
                    put(
                        &mut placed,
                        index,
                        &side,
                        HOSE_BOX,
                        from + (to - from) * (hose as f64 + 0.5) / hoses as f64,
                        FIRE_HOSE_FOOT,
                        0.0,
                        GVec3::ONE,
                    );
                }
            }
            if side.length() >= NOTICE_IN * 2.0 + 4.0 {
                for (part, along) in [
                    (NO_SMOKING, side.from + NOTICE_IN),
                    (NO_SMOKING, side.to - NOTICE_IN),
                    (AT_SEA, side.middle()),
                ] {
                    put(
                        &mut placed,
                        index,
                        &side,
                        part,
                        along,
                        NOTICE_HEIGHT,
                        NOTICE_OFF,
                        GVec3::ONE,
                    );
                }
            }
        }
    }
    placed
}

/// The areas of a room's stairs: every ramp with an end at its floor and its middle over it.
pub fn stairs_of(layout: &ShipLayout, room: &ShipRoom) -> Vec<Rect2> {
    layout
        .ramps
        .iter()
        .filter(|ramp| {
            let at_floor = (ramp.start_height - room.floor_height).abs() < 0.05
                || (ramp.end_height - room.floor_height).abs() < 0.05;
            at_floor && room.area.has_point(ramp.area.get_center())
        })
        .map(|ramp| ramp.area)
        .collect()
}

/// Where across a room its lane lines run: LANE apart from its middle, LINE_OFF_WALL and more
/// off its sides (Unity's `Lines(ShipRoom)`).
pub(crate) fn lane_lines(room: &ShipRoom) -> Vec<f64> {
    let middle = room.area.get_center().y;
    let reach = room.area.size.y * 0.5 - LINE_OFF_WALL;
    let count = (reach / LANE).floor() as i32;
    (-count..=count).map(|k| middle + k as f64 * LANE).collect()
}

/// Whether a point of her plan is the room's deck to paint: her deck at its floor under it,
/// clear of its stairs and of everything standing on it.
pub fn on_deck(layout: &ShipLayout, room: &ShipRoom, stairs: &[Rect2], at: Vec2) -> bool {
    let under = layout.platforms.iter().any(|platform| {
        (platform.height - room.floor_height).abs() < 0.05 && platform.contains(at.x, at.y)
    });
    if !under {
        return false;
    }
    if stairs
        .iter()
        .any(|stair| stair.grow(KEEP_CLEAR + LINE_WIDTH).has_point(at))
    {
        return false;
    }
    !layout.blockers.iter().any(|blocker| {
        if blocker.bottom > room.floor_height + 0.05 || blocker.top <= room.floor_height + 0.05 {
            return false;
        }
        if blocker.shape == BlockerShape::Cylinder {
            at.distance_to(blocker.centre) <= blocker.radius + LINE_WIDTH
        } else {
            blocker.area.grow(LINE_WIDTH).has_point(at)
        }
    })
}

/// The stretches of a line over the room's deck, each SHORTEST or longer.
pub fn runs(
    layout: &ShipLayout,
    room: &ShipRoom,
    stairs: &[Rect2],
    from: Vec2,
    to: Vec2,
) -> Vec<(Vec2, Vec2)> {
    let mut found = Vec::new();
    let length = from.distance_to(to);
    let count = ((length / STEP).ceil() as i32).max(1);
    let mut start = f64::NAN;
    for i in 0..=count {
        let along = length * i as f64 / count as f64;
        let on = on_deck(layout, room, stairs, from.lerp(to, i as f64 / count as f64));
        if on && start.is_nan() {
            start = along;
        }
        if (!on || i == count) && !start.is_nan() {
            let end = if on {
                along
            } else {
                length * (i - 1) as f64 / count as f64
            };
            if end - start >= SHORTEST {
                found.push((from.lerp(to, start / length), from.lerp(to, end / length)));
            }
            start = f64::NAN;
        }
    }
    found
}

fn paint(placed: &mut Vec<Placed>, room: &ShipRoom, index: usize, a: Vec2, b: Vec2) {
    let along = (b - a).normalized();
    let facing = Vec2::new(along.y, -along.x);
    let middle = (a + b) * 0.5;
    let place = stand_scaled(
        axes::point(Vec3::new(middle.x, room.floor_height, middle.y)),
        way(along),
        way(facing),
        GVec3::Y,
        GVec3::new(a.distance_to(b) as f32, 1.0, 1.0),
    );
    placed.push(Placed {
        part: LINE,
        place,
        room: index,
    });
}

fn lashings(
    layout: &ShipLayout,
    placed: &mut Vec<Placed>,
    room: &ShipRoom,
    index: usize,
    stairs: &[Rect2],
    a: Vec2,
    b: Vec2,
) {
    let length = a.distance_to(b);
    let along = (b - a) / length;
    let across = Vec2::new(-along.y, along.x);
    let count = (length / LASHING_SPAN).floor() as i32;
    for k in 0..=count {
        let on_line = a
            + along * ((length - count as f64 * LASHING_SPAN) * 0.5)
            + along * (k as f64 * LASHING_SPAN);
        for side in [-1.0, 1.0] {
            let at = on_line + across * (side * LASHING_OFF);
            if on_deck(layout, room, stairs, at) {
                let place = stand_scaled(
                    axes::point(Vec3::new(at.x, room.floor_height, at.y)),
                    way(along),
                    way(Vec2::new(along.y, -along.x)),
                    GVec3::Y,
                    GVec3::ONE,
                );
                placed.push(Placed {
                    part: LASHING,
                    place,
                    room: index,
                });
            }
        }
    }
}

/// A yellow box round a stair, KEEP_CLEAR out from it, where the deck is under it.
fn keep_clear_box(
    layout: &ShipLayout,
    placed: &mut Vec<Placed>,
    room: &ShipRoom,
    index: usize,
    stairs: &[Rect2],
    which: usize,
) {
    let stair = stairs[which];
    let area = stair.grow(KEEP_CLEAR);
    let corners = [
        area.position,
        Vec2::new(area.end().x, area.position.y),
        area.end(),
        Vec2::new(area.position.x, area.end().y),
    ];
    // Unity's dropped every stair equal to this one.
    let others: Vec<Rect2> = stairs
        .iter()
        .copied()
        .filter(|other| *other != stair)
        .collect();
    for corner in 0..4 {
        for (a, b) in runs(
            layout,
            room,
            &others,
            corners[corner],
            corners[(corner + 1) % 4],
        ) {
            paint(placed, room, index, a, b);
        }
    }
}

fn stiffeners(
    layout: &ShipLayout,
    placed: &mut Vec<Placed>,
    room: &ShipRoom,
    index: usize,
    side: &Side,
    from: f64,
    to: f64,
) {
    let count = ((to - from) / STIFFENER_PITCH).floor() as i32;
    for k in 0..=count {
        let along = from
            + ((to - from) - count as f64 * STIFFENER_PITCH) * 0.5
            + k as f64 * STIFFENER_PITCH;
        let foot = side.at(along, 0.0, 0.0);
        let deck = machinery::deckhead(layout, Vec2::new(foot.x, foot.z), room.floor_height);
        if deck.is_nan() {
            continue;
        }
        put(
            placed,
            index,
            side,
            STIFFENER,
            along,
            0.0,
            0.0,
            GVec3::new(
                1.0,
                1.0,
                (deck - hold_fittings::PLANK - room.floor_height) as f32,
            ),
        );
    }
}

/// A part on a side's face at a distance along it, a height over the floor and so far off it,
/// scaled along its own axes.
#[allow(clippy::too_many_arguments)]
fn put(
    placed: &mut Vec<Placed>,
    index: usize,
    side: &Side,
    part: &'static str,
    along: f64,
    up: f64,
    off: f64,
    scale: GVec3,
) {
    let at = side.at(along, up, off);
    let facing = -side.outward;

    // The reader's right as it faces the wall: a turn of the model's own, never a mirror of it.
    let across = Vec2::new(facing.y, -facing.x);
    let place = stand_scaled(axes::point(at), way(across), way(facing), GVec3::Y, scale);
    placed.push(Placed {
        part,
        place,
        room: index,
    });
}
