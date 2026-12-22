//! Where each of her rooms bursts under pressure, laid into her data by the `bursts` example.

use crate::furnishing::number;
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::flood_cell::{CellKind, FloodCell};
use sim::sinking::ship_opening::{OpeningKind, OpeningStart, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

/// Metres: a side stove in, along her and up, under her portholes; a deck torn, along and across.
const STOVE: Vec2 = Vec2 { x: 1.8, y: 0.7 };
const TORN: Vec2 = Vec2 { x: 1.4, y: 0.5 };

/// Metres: the middle of a stove side over its floor.
const WAIST: f64 = 0.95;
/// Metres: a floor this near her main deck or over it has a house's side by it, not her plating.
const UNDER_DECK: f64 = -0.5;
/// Metres: half a wall, the room's area running to the middle of its walls.
const HALF_WALL: f64 = 0.2;

/// Metres of sea a tank's side holds, and hers over what stands on it at rest, by her depth.
const TANK_BY_DEPTH: f64 = 0.6;
const PLATING_BY_DEPTH: f64 = 0.45;
/// Metres the sea stands over her main deck there first: none sinks a ship that would float.
const OVER_DECK: f64 = 1.0;
/// Metres of sea her decks hold from under: at most this share of the air a room can stand under.
const OUT_HEAD: f64 = 1.8;
const OUT_HEAD_BY_HEIGHT: f64 = 0.55;

/// Share of her length between two on one side.
const APART: f64 = 1.0 / 12.0;

/// Share of its head at which a stove side weeps, late or it fills her unseen, and how much, m².
const WEEPS: f64 = 0.9;
const WEEP_AREA: f64 = 0.004;

/// m² of hole, by the room's volume.
const ROOM_A_HOLE: f64 = 250.0;
const LEAST_HOLE: f64 = 0.4;
const MOST_HOLE: f64 = 1.2;
const TORN_HOLE: f64 = 0.35;

/// Metres clear before it, in a passage too, and from a room's wall to the side that bursts.
const CLEAR: f64 = 0.45;
const OFF_SIDE: f64 = 2.5;
/// Metres between two places tried along a wall.
const TRIED: f64 = 0.4;
const SLIVER: f64 = 0.01;

/// Her rooms' bursts: each side of a walked cell the sea or a tank lies behind, and its deckhead.
pub fn laid_bursts(layout: &ShipLayout) -> Vec<ShipOpening> {
    let Some(structure) = &layout.structure else {
        return Vec::new();
    };

    let mut sites: Vec<(f64, usize, ShipOpening)> = Vec::new();
    for (index, cell) in structure.cells.iter().enumerate() {
        let rooms: Vec<&ShipRoom> = layout
            .rooms
            .iter()
            .filter(|room| cell.rooms.contains(&room.name) && !room.crawl_space)
            .filter(|room| cell.low.y - SLIVER <= room.floor_height)
            .filter(|room| cell.high.y - room.floor_height >= WAIST + STOVE.y * 0.5)
            .collect();
        if rooms.is_empty() || cell.kind == CellKind::OpenWell {
            continue;
        }

        let walked: f64 = rooms.iter().map(|room| room.area.get_area()).sum();
        let mut add = |site: Option<ShipOpening>| {
            sites.extend(site.map(|opening| (walked, index, opening)));
        };
        for side in [-1, 1] {
            add(stove(layout, structure, cell, &rooms, side));
        }

        add(torn(layout, structure, cell, &rooms));
    }

    spread(sites, length_of(structure) * APART)
}

/// The most walked first, none within `apart` of another on its side of her.
fn spread(mut sites: Vec<(f64, usize, ShipOpening)>, apart: f64) -> Vec<ShipOpening> {
    sites.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept: Vec<(usize, ShipOpening)> = Vec::new();
    for (_, index, site) in sites {
        let way = |opening: &ShipOpening| (opening.facing(), opening.centre.z > 0.0);
        let near = |other: &ShipOpening| {
            let beside = other.facing() == 1 || way(other) == way(&site);
            other.facing() == site.facing()
                && beside
                && (other.centre.x - site.centre.x).abs() < apart
        };
        if !kept.iter().any(|(_, other)| near(other)) {
            kept.push((index, site));
        }
    }

    // A level ship presses both sides alike, and the first of a room's gives way.
    kept.sort_by_key(|(index, opening)| {
        let starboard = opening.centre.z > 0.0;
        (*index, opening.facing() == 1, starboard == (index % 2 == 0))
    });
    kept.into_iter().map(|(_, opening)| opening).collect()
}

fn length_of(structure: &ShipStructure) -> f64 {
    let least = structure.cells.iter().map(|cell| cell.low.x);
    let most = structure.cells.iter().map(|cell| cell.high.x);
    most.fold(f64::NEG_INFINITY, f64::max) - least.fold(f64::INFINITY, f64::min)
}

/// In through the wall on that side, nearest amidships of the cell where it is clear.
fn stove(
    layout: &ShipLayout,
    structure: &ShipStructure,
    cell: &FloodCell,
    rooms: &[&ShipRoom],
    side: i32,
) -> Option<ShipOpening> {
    let way = f64::from(side);
    let edge = if side > 0 { cell.high.z } else { cell.low.z };
    let middle = (cell.low.x + cell.high.x) * 0.5;
    let mut best: Option<(f64, ShipOpening)> = None;
    for room in rooms.iter().filter(|room| room.floor_height < UNDER_DECK) {
        let wall = if side > 0 {
            room.area.end().y
        } else {
            room.area.position.y
        };
        let y = room.floor_height + WAIST;
        let from = room.area.position.x.max(cell.low.x) + STOVE.x * 0.5 + SLIVER;
        let to = room.area.end().x.min(cell.high.x) - STOVE.x * 0.5 - SLIVER;
        let mut x = from;
        while x <= to {
            let at = x;
            x += TRIED;
            let shell = structure
                .section_at(at)
                .map_or(f64::NAN, |section| section.shell_at(y, side));
            let (z, beyond) = if (shell - edge) * way <= SLIVER {
                (shell, ShipOpening::SEA.to_string())
            } else {
                let next = Vec3::new(at, y, edge + way * 0.1);
                match cell_of(structure, next) {
                    Some(next) if next.rooms.is_empty() && spans(next, at) => {
                        (edge, next.name.clone())
                    }
                    _ => continue,
                }
            };
            if z.is_nan() || (z - wall).abs() > OFF_SIDE {
                continue;
            }

            let centre = Vec3::new(at, y, z);
            let size = Vec3::new(STOVE.x, STOVE.y, 0.0);
            let before = Rect2::from_xywh(
                at - STOVE.x * 0.5,
                if side > 0 {
                    wall - HALF_WALL - CLEAR
                } else {
                    wall + HALF_WALL
                },
                STOVE.x,
                CLEAR,
            );
            if !clear(layout, before, room.floor_height, y)
                || pierced(structure, centre, size, 2)
                || !holds(cell, centre, size)
            {
                continue;
            }

            let off = (at - middle).abs();
            if best.as_ref().is_some_and(|(least, _)| *least <= off) {
                continue;
            }

            let bottom = y - STOVE.y * 0.5;
            let depth = -structure.keel_y;
            let head = rounded(if beyond == ShipOpening::SEA {
                let rest = (structure.waterline_y - bottom).max(0.0);
                (rest + depth * PLATING_BY_DEPTH).max(OVER_DECK - bottom)
            } else {
                depth * TANK_BY_DEPTH
            });
            let named = if side > 0 { "s" } else { "p" };
            let hole = (cell.volume() / ROOM_A_HOLE).clamp(LEAST_HOLE, MOST_HOLE);
            best = Some((
                off,
                ShipOpening {
                    name: format!("burst_{}_{named}", cell.name),
                    kind: OpeningKind::Burst,
                    joins: vec![cell.name.clone(), beyond],
                    centre: Vec3::new(rounded(at), rounded(y), rounded(z)),
                    size,
                    area: rounded(hole),
                    starts: OpeningStart::Shut,
                    leak_head: rounded(head * WEEPS),
                    collapse_head: head,
                    leak_area: WEEP_AREA,
                    opens_toward: cell.name.clone(),
                    ..ShipOpening::default()
                },
            ));
        }
    }

    best.map(|(_, opening)| opening)
}

/// Up through its deckhead, where a deck over it is clear: a hatch that gives way first will do.
fn torn(
    layout: &ShipLayout,
    structure: &ShipStructure,
    cell: &FloodCell,
    rooms: &[&ShipRoom],
) -> Option<ShipOpening> {
    let hatched = structure.openings.iter().any(|opening| {
        opening.kind != OpeningKind::Burst
            && opening.facing() == 1
            && (opening.centre.y - cell.high.y).abs() < SLIVER
            && opening.joins.contains(&cell.name)
    });
    if hatched {
        return None;
    }

    let middle = Vec2::new(
        (cell.low.x + cell.high.x) * 0.5,
        (cell.low.z + cell.high.z) * 0.5,
    );
    let mut best: Option<(f64, Vec3, String)> = None;
    for room in rooms {
        let inner = room.area.grow(-CLEAR);
        let mut x = inner.position.x;
        while x <= inner.end().x {
            let mut z = inner.position.y;
            while z <= inner.end().y {
                let centre = Vec3::new(x, cell.high.y, z);
                z += TRIED;
                let off = Vec2::new(centre.x, centre.z).distance_to(middle);
                if best.as_ref().is_some_and(|(least, ..)| *least <= off) {
                    continue;
                }

                let area = Rect2::from_xywh(
                    centre.x - TORN.x * 0.5,
                    centre.z - TORN.y * 0.5,
                    TORN.x,
                    TORN.y,
                );
                let decked = layout.platforms.iter().any(|platform| {
                    (platform.height - cell.high.y).abs() < 0.15 && platform.area.encloses(area)
                });
                let over = area.grow(CLEAR * 0.5);
                let size = Vec3::new(TORN.x, 0.0, TORN.y);
                if !decked
                    || !clear(layout, over, cell.high.y, cell.high.y + 1.0)
                    || pierced(structure, centre, size, 1)
                {
                    continue;
                }

                let above = cell_of(structure, centre + Vec3::UP * 0.1);
                let beyond = above.map_or(ShipOpening::SKY.to_string(), |next| next.name.clone());
                best = Some((off, centre, beyond));
            }
            x += TRIED;
        }
    }

    best.map(|(_, centre, beyond)| ShipOpening {
        name: format!("burst_{}_up", cell.name),
        kind: OpeningKind::Burst,
        joins: vec![cell.name.clone(), beyond.clone()],
        centre: Vec3::new(rounded(centre.x), centre.y, rounded(centre.z)),
        size: Vec3::new(TORN.x, 0.0, TORN.y),
        area: TORN_HOLE,
        starts: OpeningStart::Shut,
        collapse_head: rounded(OUT_HEAD.min((cell.high.y - cell.low.y) * OUT_HEAD_BY_HEIGHT)),
        opens_toward: beyond,
        ..ShipOpening::default()
    })
}

/// No solid, stairs or fixed piece of hers from `low` to `high` over it; what is loose moves off.
fn clear(layout: &ShipLayout, area: Rect2, low: f64, high: f64) -> bool {
    let blocked = layout.blockers.iter().any(|blocker| {
        let round = Rect2::from_xywh(
            blocker.centre.x - blocker.radius,
            blocker.centre.y - blocker.radius,
            blocker.radius * 2.0,
            blocker.radius * 2.0,
        );
        let held = if blocker.shape == BlockerShape::Box {
            blocker.area
        } else {
            round
        };
        !blocker.loose
            && blocker.bottom < high
            && blocker.top > low + SLIVER
            && held.intersects(area, false)
    });
    let stepped = layout.ramps.iter().any(|ramp| {
        ramp.area.intersects(area, false)
            && ramp.start_height.min(ramp.end_height) < high
            && ramp.start_height.max(ramp.end_height) > low - SLIVER
    });
    !blocked && !stepped
}

/// Another opening on the same plane, touching it.
fn pierced(structure: &ShipStructure, centre: Vec3, size: Vec3, axis: usize) -> bool {
    structure.openings.iter().any(|opening| {
        !matches!(opening.kind, OpeningKind::Burst | OpeningKind::Leak)
            && opening.facing() == axis as i32
            && (opening.centre[axis] - centre[axis]).abs() < 0.3
            && (0..3).filter(|&along| along != axis).all(|along| {
                (opening.centre[along] - centre[along]).abs()
                    < (opening.size[along] + size[along]) * 0.5 + SLIVER
            })
    })
}

fn holds(cell: &FloodCell, centre: Vec3, size: Vec3) -> bool {
    centre.y - size.y * 0.5 >= cell.low.y - SLIVER && centre.y + size.y * 0.5 <= cell.high.y
}

/// The whole of a stove side about `x` along her.
fn spans(cell: &FloodCell, x: f64) -> bool {
    x - STOVE.x * 0.5 >= cell.low.x && x + STOVE.x * 0.5 <= cell.high.x
}

fn cell_of(structure: &ShipStructure, point: Vec3) -> Option<&FloodCell> {
    structure.cells.iter().find(|cell| {
        (0..3).all(|axis| point[axis] > cell.low[axis] && point[axis] < cell.high[axis])
    })
}

fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Her data's text with `bursts` in place of any it had, after her other openings.
pub fn burst_text(text: &str, bursts: &[ShipOpening]) -> String {
    const OPEN: &str = "\n    \"openings\": [\n";
    const SPLIT: &str = "\n      },\n";
    const CLOSE: &str = "\n      }";
    let mark = format!("\n        \"kind\": {},", OpeningKind::Burst as i32);
    let three = |v: Vec3| format!("[{}, {}, {}]", number(v.x), number(v.y), number(v.z));
    let made = bursts.iter().map(|one| {
        format!(
            "      {{\n        \"class\": \"ShipOpening\",\n        \"name\": \"{}\",{mark}\n        \
             \"joins\": [\"{}\", \"{}\"],\n        \"centre\": {},\n        \"size\": {},\n        \
             \"area\": {},\n        \"starts\": {},\n        \"flip_chance\": 0.0,\n        \
             \"shuts_at_hit\": false,\n        \"shut_time\": 0.0,\n        \"leak_head\": {},\n        \
             \"collapse_head\": {},\n        \"leak_area\": {},\n        \"opens_toward\": \"{}\"",
            one.name,
            one.joins[0],
            one.joins[1],
            three(one.centre),
            three(one.size),
            number(one.area),
            one.starts as i32,
            number(one.leak_head),
            number(one.collapse_head),
            number(one.leak_area),
            one.opens_toward,
        )
    });
    let start = text.find(OPEN).expect("her openings") + OPEN.len();
    let end = start + text[start..].find("\n    ]").expect("her openings' end");
    let all: Vec<String> = text[start..end]
        .split(SPLIT)
        .filter(|entry| !entry.contains(&mark))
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
