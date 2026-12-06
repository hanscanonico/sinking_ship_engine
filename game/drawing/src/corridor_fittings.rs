//! Her passages and first-class corridors dressed (the Godot game's RoomDressing._passage,
//! Handrail and _signs), in the models of tools/models/corridors.py, from her data alone
//! (Unity's `CorridorFittings`): a teak handrail on brass brackets along each long wall, a
//! hand's height over the floor or over a stair beside it — straight between where a stair
//! begins and ends — and stopping short of the wall's top; a lifebelt on the longest stretch
//! with no stair beside it, and fire buckets over a head's height across from it. And over each
//! doorway out of a passage, a corridor, a machinery space or a hold into another room, on the
//! doorway's head, an enamel plate in a brass rim naming the room beyond as the HUD names it, in
//! the language played (`Kit::titled`), its letters laid out from the SignFont (`Kit::letters`)
//! and gathered with her fittings. Under a head's height everything stands flat on a wall;
//! nothing is set where a door's leaf lies open. Drawn only (D6).
//!
//! Ported against Unity's: rooms are held by their index in her layout.

use crate::axes;
use crate::fittings::{stand_scaled, way, Fittings, Kit};
use crate::machinery_fittings::BUCKETS;
use crate::paint::Finish;
use crate::room_kind::RoomKind;
use crate::room_walls::{self, RoomWalls, Wall, HEADROOM, OUTWARD, WALL_MAX};
use crate::ship_drawing::DECK_THICKNESS;
use crate::sign_font::SignFont;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

pub const RAIL: &str = "handrail";
pub const BRACKET: &str = "handrail_bracket";
pub const PLATE: &str = "sign_plate";
pub const LIFEBELT: &str = "lifebelt";

const PARTS: [&str; 5] = [RAIL, BRACKET, PLATE, LIFEBELT, BUCKETS];

/// A rail's height over the floor or stair under its foot, how far out of the wall its foot is
/// looked for, and how far past a stair's end it comes down plumb (Handrail).
pub const RAIL_HEIGHT: f64 = 0.92;
pub const RAIL_OUT: f64 = 0.065;
pub const FOOT: f64 = 0.1;
pub const DROP: f64 = 0.01;

/// A length of rail shorter than this is not drawn: a stub left between a door's leaf and its
/// doorway.
pub const SHORTEST_RAIL: f64 = 0.4;

/// A rail stops this far short of its wall's ends, and under this over its floor.
pub const RAIL_ENDS: f64 = 0.1;
pub const RAIL_TOP: f64 = 2.4;

/// A lifebelt's middle over its floor and its radius; the fire buckets' reach either side of
/// their middle and their height over their shelf (MachineryFittings).
pub const LIFEBELT_HEIGHT: f64 = 1.35;
pub const LIFEBELT_RADIUS: f64 = 0.34;
pub const BUCKETS_HALF: f64 = 0.45;
pub const BUCKETS_HIGH: f64 = 0.5;

/// The fire buckets' shelf under their rack's foot (PublicFittings.BucketsFoot).
pub const BUCKETS_FOOT: f64 = 0.8;

/// A sign: its plate's middle over the floor at most, its height, its margin past its letters;
/// its letters' em at most and at least, and their ink's lift off the enamel.
pub const SIGN_HEIGHT: f64 = 2.24;
pub const PLATE_HIGH: f64 = 0.15;
pub const PLATE_MARGIN: f64 = 0.05;
pub const EM: f64 = 0.112;
pub const LEAST_EM: f64 = 0.06;
pub const INK: f64 = 0.0155;

/// How far a doorway's frame reaches past its opening, at each side and over its head
/// (DoorFittings: a wooden casing 0.075 wide, its corner blocks 0.082): a plate stands over the
/// frame, and no wider than it, or the frame's casing and blocks stand in front of it and cut
/// its letters ("tateroom", #233).
pub const FRAME_SIDE: f64 = 0.075;
pub const FRAME_HEAD: f64 = 0.09;

/// The words a name shortened on a plate does not end on.
const DANGLING: [&str; 17] = [
    "of", "the", "and", "de", "du", "des", "la", "le", "à", "et", "en", "del", "y", "a", "el",
    "los", "las",
];

/// The kinds of room whose doorways are signed (RoomDressing.build).
const SIGNED: [RoomKind; 5] = [
    RoomKind::Engine,
    RoomKind::Boiler,
    RoomKind::Hold,
    RoomKind::Passage,
    RoomKind::FirstCorridor,
];

/// One part set down: which, where, the room it dresses (by index); whether it hangs wholly
/// over a head's height.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub room: usize,
    pub overhead: bool,
}

/// A sign: the words on it, its plate's middle on its doorway's head in her ship space, the way
/// into its room, its plate's width and its letters' em; and its doorway.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub words: String,
    pub room: usize,
    pub centre: Vec3,
    pub normal: Vec2,
    pub wide: f64,
    pub em: f64,
    /// Its doorway's width, and the height its head comes down to over the door, in her ship
    /// space.
    pub opening: f64,
    pub head: f64,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let layout = fittings.shared();
    let mut walls = RoomWalls::new(Arc::clone(layout));
    for placed in placements(
        &mut walls,
        Some(fittings.leaves()),
        Some(fittings.leaves_at()),
    ) {
        let inside = fittings.inside(probe(&layout.rooms[placed.room]));
        fittings.add(placed.part, placed.place, inside);
    }
    let kit = fittings.kit();
    let Some(font) = kit.letters().filter(|font| !font.is_empty()) else {
        return;
    };
    for sign in signs(&mut walls, font, &|name| kit.titled(name)) {
        let inside = fittings.inside(probe(&layout.rooms[sign.room]));
        let right = Vec2::new(sign.normal.y, -sign.normal.x);
        fittings.add(
            PLATE,
            stand(
                sign.centre,
                right,
                sign.normal,
                GVec3::new(sign.wide as f32, 1.0, 1.0),
            ),
            inside,
        );
        letter(fittings, font, &sign, right, inside);
    }
}

/// The handrails, lifebelts and fire buckets of a layout's passages and corridors, each with its
/// place.
pub fn placements(
    walls: &mut RoomWalls,
    leaves: Option<&[Rect2]>,
    leaves_at: Option<&[f64]>,
) -> Vec<Placed> {
    let mut placed = Vec::new();
    let kinds = walls.kinds().to_vec();
    for (index, kind) in kinds.iter().enumerate() {
        if matches!(kind, RoomKind::Passage | RoomKind::FirstCorridor) {
            passage(walls, index, &mut placed, leaves, leaves_at);
        }
    }
    placed
}

/// A passage's own (RoomDressing._passage): a handrail along each long wall, a lifebelt on the
/// longest clear of a stair, fire buckets across from it.
fn passage(
    walls: &mut RoomWalls,
    index: usize,
    placed: &mut Vec<Placed>,
    leaves: Option<&[Rect2]>,
    leaves_at: Option<&[f64]>,
) {
    let layout = Arc::clone(walls.layout());
    let room = &layout.rooms[index];
    let along_x = room.area.size.x >= room.area.size.y;
    let mut longest: Option<Wall> = None;
    let around = walls.of(index);
    for wall in &around {
        if wall.along_x() != along_x || wall.length() < 0.5 {
            continue;
        }
        handrail(walls, wall, placed, &leaves_along(wall, leaves, leaves_at));
        if stair_beside(walls, wall) || longest.is_some_and(|l| wall.length() <= l.length()) {
            continue;
        }
        longest = Some(*wall);
    }
    let Some(longest) = longest else {
        return;
    };
    let middle = longest.middle();
    let spot = longest.rect(
        middle - LIFEBELT_RADIUS,
        middle + LIFEBELT_RADIUS,
        0.0,
        0.15,
    );
    if longest.length() >= 2.0 * LIFEBELT_RADIUS + 0.2
        && walls.clear(
            spot,
            room.floor_height + 0.05,
            room.floor_height + LIFEBELT_HEIGHT + LIFEBELT_RADIUS,
        )
        && !leaf_over(leaves, leaves_at, spot, room.floor_height)
    {
        // Over its handrail, clear of it.
        put(
            placed,
            LIFEBELT,
            index,
            longest.at(middle, LIFEBELT_HEIGHT + 0.08, 0.0),
            longest.right(),
            longest.normal(),
            false,
        );
    }
    for wall in &around {
        if wall.side != (longest.side + 2) % 4 || wall.length() < 1.0 || stair_beside(walls, wall) {
            continue;
        }
        let at = wall.at(wall.middle(), HEADROOM, 0.15);
        let ceiling = walls.ceiling(room, at.x, at.z) - DECK_THICKNESS as f64;
        let shelf = wall.rect(
            wall.middle() - BUCKETS_HALF,
            wall.middle() + BUCKETS_HALF,
            0.0,
            0.3,
        );
        if ceiling >= room.floor_height + HEADROOM + BUCKETS_HIGH
            && walls.clear(
                shelf,
                room.floor_height + HEADROOM,
                room.floor_height + HEADROOM + BUCKETS_HIGH,
            )
        {
            // Their shelf at a head's height, as a public room's (PublicFittings.BucketsFoot):
            // set down at it, the rack stood 0.8 m higher, up through the deck over a low
            // passage (#282).
            put(
                placed,
                BUCKETS,
                index,
                wall.at(wall.middle(), HEADROOM - BUCKETS_FOOT, 0.0),
                wall.right(),
                wall.normal(),
                true,
            );
            return;
        }
    }
}

/// A wall's handrail, stop to stop (Handrail.build): a length of rail between each two, cut
/// where it would rise past RAIL_TOP, on a bracket every metre or nearer; none along a stretch
/// where a door's leaf lies open against the wall (the Godot game has no leaves).
fn handrail(walls: &RoomWalls, wall: &Wall, placed: &mut Vec<Placed>, leaves: &[(f64, f64)]) {
    let top = wall.floor + RAIL_TOP;
    let mut stops = stops(walls, wall);
    let (first, last) = (stops[0], stops[stops.len() - 1]);
    for &(from, to) in leaves {
        for end in [from, to] {
            if end > first && end < last && !stops.contains(&end) {
                stops.push(end);
            }
        }
    }
    stops.sort_by(f64::total_cmp);
    let rail: Vec<Vec3> = stops
        .iter()
        .map(|&along| height(walls, wall, along))
        .collect();
    for index in 0..rail.len().saturating_sub(1) {
        let mut from = rail[index];
        let mut to = rail[index + 1];
        let halfway = (stops[index] + stops[index + 1]) * 0.5;
        if (from.y > top && to.y > top) || leaves.iter().any(|&(a, b)| halfway > a && halfway < b) {
            continue;
        }
        if to.y > top {
            to = from + (to - from) * ((top - from.y) / (to.y - from.y));
        } else if from.y > top {
            from = to + (from - to) * ((top - to.y) / (from.y - to.y));
        }
        let span = to - from;
        let length = span.length();
        if length < SHORTEST_RAIL {
            continue;
        }
        let along = axes::point(span).normalize();
        let middle = axes::point((from + to) * 0.5);
        placed.push(Placed {
            part: RAIL,
            place: stand_scaled(
                middle,
                along,
                way(wall.normal()),
                GVec3::Y,
                GVec3::new(length as f32, 1.0, 1.0),
            ),
            room: wall.room,
            overhead: false,
        });
        let brackets = (length.floor() as i32).max(1);
        for bracket in 0..=brackets {
            let at = from + span * (bracket as f64 / brackets as f64);
            put(
                placed,
                BRACKET,
                wall.room,
                at,
                wall.right(),
                wall.normal(),
                false,
            );
        }
    }
}

/// Where along a wall its rail turns, in order (Handrail.stops): just short of either end, and
/// where each stair beside it that rises over its floor begins and ends — and, where a stair
/// ends in a step, DROP past that end, so the rail comes down there plumb.
pub fn stops(walls: &RoomWalls, wall: &Wall) -> Vec<f64> {
    let mut stops = vec![wall.from + RAIL_ENDS, wall.to - RAIL_ENDS];
    let probe = wall.rect(wall.from, wall.to, RAIL_OUT + FOOT, RAIL_OUT + FOOT);
    for ramp in &walls.layout().ramps {
        let ramp_top = ramp.start_height.max(ramp.end_height);
        if ramp_top <= wall.floor || !ramp.area.intersects(probe, true) {
            continue;
        }
        let low = if wall.along_x() {
            ramp.area.position.x
        } else {
            ramp.area.position.y
        };
        let high = if wall.along_x() {
            ramp.area.end().x
        } else {
            ramp.area.end().y
        };
        for (end, past) in [(low, low - DROP), (high, high + DROP)] {
            for at in [end, past] {
                let step = at != past
                    || (height(walls, wall, end).y - height(walls, wall, past).y).abs() > 0.05;
                if step
                    && at > wall.from + RAIL_ENDS
                    && at < wall.to - RAIL_ENDS
                    && !stops.contains(&at)
                {
                    stops.push(at);
                }
            }
        }
    }
    stops.sort_by(f64::total_cmp);
    stops
}

/// Where a wall's rail runs at a distance along it, on the wall's face: a hand's height over the
/// floor, or over a stair under its foot.
pub fn height(walls: &RoomWalls, wall: &Wall, along: f64) -> Vec3 {
    let at = wall.at(along, 0.0, 0.0);
    let foot = Vec2::new(at.x, at.z) + wall.normal() * (RAIL_OUT + FOOT);
    let mut surface = wall.floor;
    for ramp in &walls.layout().ramps {
        if ramp.contains(foot.x, foot.y) {
            surface = surface.max(ramp.height_at(foot.x, foot.y));
        }
    }
    Vec3::new(at.x, surface + RAIL_HEIGHT, at.z)
}

/// Every sign of a layout (RoomDressing._signs): one over each doorway out of a signed room into
/// another, on the head over it, its words the room's beyond as words names them; none where a
/// stair comes through under it, nor where no head stands over the doorway or no deckhead leaves
/// it room. A name too long for its doorway is lettered smaller, down to LEAST_EM, then
/// shortened to what comes before its first comma (the Godot game letters every one at one
/// size, however far past its doorway it runs).
pub fn signs(walls: &mut RoomWalls, font: &SignFont, words: &dyn Fn(&str) -> String) -> Vec<Sign> {
    let mut signs = Vec::new();
    let layout = Arc::clone(walls.layout());
    let kinds = walls.kinds().to_vec();
    for (index, kind) in kinds.iter().enumerate() {
        if !SIGNED.contains(kind) {
            continue;
        }
        for side in 0..4 {
            for gap in walls.gaps(index, side) {
                let other = walls.beyond(index, side, gap);
                if other == -1 || other as usize == index {
                    continue;
                }
                let text = words(&layout.rooms[other as usize].name);
                if let Some(sign) = sign_over(walls, font, index, side, gap, text) {
                    signs.push(sign);
                }
            }
        }
    }
    signs
}

fn sign_over(
    walls: &mut RoomWalls,
    font: &SignFont,
    index: usize,
    side: usize,
    gap: (f64, f64),
    text: String,
) -> Option<Sign> {
    let layout = Arc::clone(walls.layout());
    let room = &layout.rooms[index];
    let middle = (gap.0 + gap.1) * 0.5;
    let inward = -OUTWARD[side];

    // The doorway's head: a wall across its middle from over a door's height up to the plate's
    // top.
    let line = room_walls::on_side(room, side, middle, 0.0);
    let mut head: Option<usize> = None;
    for found in walls.near(Rect2::new(line, Vec2::ZERO).grow(WALL_MAX)) {
        let blocker = &layout.blockers[found];
        if room_walls::is_wall(blocker)
            && blocker.area.grow(0.01).has_point(line)
            && blocker.bottom > room.floor_height + 1.7
            && blocker.bottom < room.floor_height + SIGN_HEIGHT + PLATE_HIGH
            && head.is_none_or(|head| blocker.bottom < layout.blockers[head].bottom)
        {
            head = Some(found);
        }
    }
    let head = &layout.blockers[head?];
    let under = walls.ceiling(room, line.x + inward.x * 0.2, line.y + inward.y * 0.2)
        - DECK_THICKNESS as f64;
    // Over the frame round the door, and under the deckhead.
    let centre_height =
        SIGN_HEIGHT.max(head.bottom - room.floor_height + FRAME_HEAD + PLATE_HIGH * 0.5);
    if centre_height > under - room.floor_height - PLATE_HIGH * 0.5 - 0.01
        || head.top < room.floor_height + centre_height + PLATE_HIGH * 0.5 - 0.01
    {
        return None;
    }

    // Its face toward the room.
    let face = if side.is_multiple_of(2) {
        if inward.y > 0.0 {
            head.area.end().y
        } else {
            head.area.position.y
        }
    } else if inward.x > 0.0 {
        head.area.end().x
    } else {
        head.area.position.x
    };
    let depth = (face - room_walls::line_of(room, side))
        * if side.is_multiple_of(2) {
            inward.y
        } else {
            inward.x
        };
    let at = room_walls::on_side(room, side, middle, depth + 0.002);

    // Lettered to fit over its doorway's frame and no wider: the name cut at its first comma if
    // it will not go, then word by word from its end; a word that will not go, none.
    let room_for = (gap.1 - gap.0) + 2.0 * FRAME_SIDE - 2.0 * PLATE_MARGIN;
    let text = fitted(font, &text, room_for);
    if text.is_empty() {
        return None;
    }
    let width = font.width(&text) as f64;
    let em = EM.min(room_for / width.max(0.01));
    let wide = width * em + 2.0 * PLATE_MARGIN;

    // None where a flight comes through under it: a body on it would stand in the sign.
    let along_plan = if side.is_multiple_of(2) {
        Vec2::new(1.0, 0.0)
    } else {
        Vec2::new(0.0, 1.0)
    };
    let plate = Rect2::new(at, Vec2::ZERO)
        .grow(0.25)
        .expand(at + along_plan * (wide * 0.5 + 0.25))
        .expand(at - along_plan * (wide * 0.5 + 0.25));
    if walls.over_a_ramp(plate, room.floor_height, room.floor_height + centre_height) {
        return None;
    }
    Some(Sign {
        words: text,
        room: index,
        centre: Vec3::new(at.x, room.floor_height + centre_height, at.y),
        normal: inward,
        wide,
        em,
        opening: gap.1 - gap.0,
        head: head.bottom,
    })
}

/// A name as it goes on a plate so wide at no less than the least em: whole, else up to its
/// first comma, else without its last words (and never ending on "of" or "de"); empty when not
/// even its first word goes.
pub fn fitted(font: &SignFont, text: &str, room_for: f64) -> String {
    let goes = |words: &str| font.width(words) as f64 * LEAST_EM <= room_for;
    if goes(text) {
        return text.to_owned();
    }
    let text = match text.find(", ") {
        Some(comma) if comma > 0 => &text[..comma],
        _ => text,
    };
    let mut words: Vec<&str> = text.split(' ').collect();
    while !words.is_empty() && !goes(&words.join(" ")) {
        words.pop();
        while words.len() > 1 && DANGLING.contains(&words[words.len() - 1].to_lowercase().as_str())
        {
            words.pop();
        }
    }
    words.join(" ")
}

/// A sign's letters on its plate: a quad to each glyph, centred on it, its capitals' middle at
/// the plate's.
fn letter(fittings: &mut Fittings, font: &SignFont, sign: &Sign, right: Vec2, inside: bool) {
    let across = way(right);
    let normal = way(sign.normal);
    let centre = axes::point(sign.centre) + normal * INK as f32;
    crate::lettering::line(
        font,
        &sign.words,
        centre,
        across,
        normal,
        sign.em as f32,
        |quad| {
            fittings.add_quad(quad.corners, quad.uvs, quad.normal, inside, Finish::Letters);
        },
    );
}

/// Where along a wall a door's leaf lies open against it on its floor, a little grown.
fn leaves_along(
    wall: &Wall,
    leaves: Option<&[Rect2]>,
    leaves_at: Option<&[f64]>,
) -> Vec<(f64, f64)> {
    let (Some(leaves), Some(leaves_at)) = (leaves, leaves_at) else {
        return Vec::new();
    };
    let strip = wall.rect(wall.from, wall.to, 0.0, 0.25);
    leaves
        .iter()
        .zip(leaves_at)
        .filter_map(|(leaf, &at)| {
            let leaf = leaf.grow(0.05);
            ((at - wall.floor).abs() < 0.3 && leaf.intersects(strip, false)).then(|| {
                if wall.along_x() {
                    (leaf.position.x, leaf.end().x)
                } else {
                    (leaf.position.y, leaf.end().y)
                }
            })
        })
        .collect()
}

fn stair_beside(walls: &RoomWalls, wall: &Wall) -> bool {
    walls.over_a_ramp(
        wall.rect(wall.from, wall.to, 0.0, 0.5),
        wall.floor,
        wall.floor + 2.5,
    )
}

fn leaf_over(
    leaves: Option<&[Rect2]>,
    leaves_at: Option<&[f64]>,
    strip: Rect2,
    floor: f64,
) -> bool {
    let (Some(leaves), Some(leaves_at)) = (leaves, leaves_at) else {
        return false;
    };
    leaves
        .iter()
        .zip(leaves_at)
        .any(|(leaf, &at)| (at - floor).abs() < 0.3 && leaf.grow(0.05).intersects(strip, false))
}

fn probe(room: &ShipRoom) -> GVec3 {
    let middle = room.area.get_center();
    axes::point_of(middle.x, room.floor_height + 1.0, middle.y)
}

fn put(
    placed: &mut Vec<Placed>,
    part: &'static str,
    room: usize,
    at: Vec3,
    across: Vec2,
    front: Vec2,
    overhead: bool,
) {
    placed.push(Placed {
        part,
        place: stand(at, across, front, GVec3::ONE),
        room,
        overhead,
    });
}

fn stand(at: Vec3, across: Vec2, front: Vec2, scale: GVec3) -> Mat4 {
    stand_scaled(axes::point(at), way(across), way(front), GVec3::Y, scale)
}
