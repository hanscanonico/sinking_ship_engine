//! What she is anchored and moored by, on the open deck at her ends (EndDeck), placed by rules
//! on her data as the Godot game places it (ShipFittings' ground tackle, MooringGear) (Unity's
//! `MooringFittings`): at her bow her anchor cable, led along the deck from each cable holder's
//! forward face to its hawse pipe — or, where she has none, from a hawse pipe each side of her
//! stem aft to a spurling pipe —, every link of it laid (tools/models/mooring.py's chain_cable,
//! a fathom at a time); at each end, either side, a pair of mooring bitts as near the end as
//! fits, and a coil of line flaked down beside it, its end led toward them. None of it is in her
//! data's blockers, so all of it lies under a step over its deck, where bodies walk: wholly on
//! the deck, outdoors, clear of every blocker and stair (EndDeck::bare), of the cable, of each
//! other, and CLEAR_OF where a seat starts or a boarding ladder comes over her side. Drawn only
//! (D6).
//!
//! Ported against Unity's: `placements` takes the sorting indoors or out it reads (Unity's made
//! its own, `ShipDrawing.Indoors`); `dress` gives it the fittings'.

use crate::axes;
use crate::end_deck::{self, EndDeck};
use crate::fittings::{stand, stand_scaled, way, Fittings, Kit};
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;

pub const BITTS: &str = "mooring_bitts";
pub const COIL: &str = "rope_coil";
pub const PIPE: &str = "deck_pipe";
pub const CHAIN: &str = "chain_cable";

const PARTS: [&str; 4] = [BITTS, COIL, PIPE, CHAIN];

/// The bitts' and the coil's boxes over all about their pivots, in her plan: along her (x) and
/// across her.
pub fn bitts_box() -> Rect2 {
    Rect2::from_xywh(-0.42, -0.15, 0.84, 0.3)
}
pub const BITTS_TALL: f64 = 0.3;
pub fn coil_box() -> Rect2 {
    Rect2::from_xywh(-0.29, -0.3, 0.81, 0.59)
}
pub const COIL_TALL: f64 = 0.14;

/// How far in from the deck's end a pair of bitts stands, and in from her side; tried
/// BITTS_STEP further in each time, BITTS_TRIES times.
pub(crate) const BITTS_FROM_END: f64 = 1.6;
pub(crate) const BITTS_IN: f64 = 0.3;
pub(crate) const BITTS_STEP: f64 = 0.4;
pub(crate) const BITTS_TRIES: i32 = 11;

/// How much further from the end, and in from her side, a pair's coil lies.
pub(crate) const COIL_ALONG: f64 = 1.0;
pub(crate) const COIL_IN: f64 = 0.5;

/// How near where a seat starts, or a boarding ladder comes aboard, none of it lies.
pub(crate) const CLEAR_OF: f64 = 1.0;

/// The model's fathom of cable, and its pipe's flange: a hawse pipe's, a spurling pipe's
/// smaller.
pub const FATHOM: f64 = 1.0;
pub const HAWSE_RADIUS: f64 = 0.2;
pub(crate) const SPURLING_RADIUS: f64 = 0.13;
pub const PIPE_RISE: f64 = 0.07;

/// How far either side of its line, and how high, a cable's links reach (mooring.py's links: on
/// edge, the stud between).
pub const CHAIN_HALF: f64 = 0.11;
pub const CHAIN_TALL: f64 = 0.22;

/// The least a fore deck takes ground tackle on, along her and across her; how far round the
/// cable the deck has to be bare.
pub(crate) const TACKLE_LONG: f64 = 5.0;
pub(crate) const TACKLE_WIDE: f64 = 4.0;
pub(crate) const LAID: f64 = 0.2;

/// How far short of the deck's end a hawse pipe stands; how much of the deck a cable holder's
/// hawse pipe keeps outboard of it; how far from the end a spurling pipe may stand, the
/// furthest first.
pub(crate) const HAWSE_IN: f64 = 0.8;
pub(crate) const HAWSE_SIDE: f64 = 2.15;
pub(crate) const SPURLING_IN: [f64; 5] = [3.6, 3.0, 2.4, 1.8, 1.2];

/// Her data's name for a cable holder, whose cable is led to its hawse pipe.
pub const CABLE_HOLDER: &str = "cable holder";

/// One part set down: which and where; what it covers of her plan, and how high over its deck.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub footprint: Rect2,
    pub height: f64,
    pub tall: f64,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let placed = {
        let indoors = fittings.indoors();
        let sorting = indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool);
        placements(fittings.layout(), sorting)
    };
    for placed in placed {
        fittings.add(placed.part, placed.place, false);
    }
}

/// Everything placed on her end decks, the ground tackle first, sorting indoors or out by the
/// sorting given (C1's `ShipDrawing::indoors`).
pub fn placements(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Placed> {
    let mut placed = Vec::new();
    let mut kept = Vec::new();
    let fore = EndDeck::of(layout, indoors, 1.0);
    if let Some(fore) = &fore {
        tackle(layout, indoors, fore, &mut placed, &mut kept);
    }
    for toward in [1.0, -1.0] {
        let aft;
        let deck = if toward > 0.0 {
            fore.as_ref()
        } else {
            aft = EndDeck::of(layout, indoors, toward);
            aft.as_ref()
        };
        if let Some(deck) = deck {
            moorings(layout, indoors, deck, toward, &mut placed, &kept);
        }
    }
    placed
}

fn tackle(
    layout: &ShipLayout,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    fore: &EndDeck,
    placed: &mut Vec<Placed>,
    kept: &mut Vec<Rect2>,
) {
    let area = fore.spread;
    let end = area.end().x;
    if area.size.x < TACKLE_LONG || area.size.y < TACKLE_WIDE {
        return;
    }
    let Some(bow) = fore.across(end - HAWSE_IN) else {
        return;
    };
    let mut held = false;
    for blocker in &layout.blockers {
        if blocker.name != CABLE_HOLDER
            || (blocker.bottom - fore.height).abs() > 1e-6
            || !fore.holds(layout, blocker.area.get_center())
        {
            continue;
        }
        held = true;
        let line = blocker.area.get_center().y;
        let face = Vec2::new(blocker.area.end().x, line);
        let hawse = Vec2::new(reach(layout, fore, face) - HAWSE_IN, line);
        let clear = face + Vec2::new(LAID, 0.0);
        if hawse.x <= clear.x || !lies(layout, indoors, fore, clear, hawse) {
            continue;
        }
        pipe_at(placed, hawse, fore.height, HAWSE_RADIUS);
        cable(placed, hawse, face, fore.height);
        kept.push(boxed(face, hawse).grow(LAID));
    }
    if held {
        return;
    }
    let middle = (bow.0 + bow.1) * 0.5;
    for side in [-1.0, 1.0] {
        let hawse = Vec2::new(end - HAWSE_IN, middle + side * (bow.1 - bow.0) * 0.33);
        for spurling in SPURLING_IN {
            let pipe = Vec2::new(end - spurling, middle + side * 0.45);
            if !lies(layout, indoors, fore, hawse, pipe) {
                continue;
            }
            pipe_at(placed, hawse, fore.height, HAWSE_RADIUS);
            pipe_at(placed, pipe, fore.height, SPURLING_RADIUS);
            cable(placed, hawse, pipe, fore.height);
            kept.push(boxed(hawse, pipe).grow(LAID));
            break;
        }
    }
}

/// How far forward the deck's pieces carry her line along through a point, each HAWSE_SIDE
/// outboard of it.
fn reach(layout: &ShipLayout, deck: &EndDeck, from: Vec2) -> f64 {
    let mut reach = from.x;
    let mut carried = true;
    while carried {
        carried = false;
        for &piece in &deck.pieces {
            let area = layout.platforms[piece].area;
            let outboard = if from.y >= 0.0 {
                area.end().y - from.y
            } else {
                from.y - area.position.y
            };
            if area.position.x <= reach + 0.001
                && area.end().x > reach + 0.001
                && area.position.y <= from.y
                && from.y <= area.end().y
                && outboard >= HAWSE_SIDE
            {
                reach = area.end().x;
                carried = true;
            }
        }
    }
    reach
}

/// Whether a cable between two points of her plan, and the pipes at its ends, lies all along on
/// the deck, outdoors and bare.
fn lies(
    layout: &ShipLayout,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    deck: &EndDeck,
    from: Vec2,
    to: Vec2,
) -> bool {
    let steps = ((from.distance_to(to) / 0.25).ceil() as i32).max(1);
    for step in 0..=steps {
        let at = from + (to - from) * (step as f64 / steps as f64);
        let about = Rect2::from_xywh(at.x - LAID, at.y - LAID, LAID * 2.0, LAID * 2.0);
        if !deck.bare(layout, about, PIPE_RISE) {
            return false;
        }
        if indoors.is_some_and(|indoors| indoors(axes::point_of(at.x, deck.height + 0.5, at.y))) {
            return false;
        }
    }
    true
}

fn pipe_at(placed: &mut Vec<Placed>, at: Vec2, deck: f64, radius: f64) {
    let across = (radius / HAWSE_RADIUS) as f32;
    let place = stand_scaled(
        axes::point_of(at.x, deck, at.y),
        way(Vec2::new(0.0, 1.0)),
        way(Vec2::new(1.0, 0.0)),
        GVec3::Y,
        GVec3::new(across, across, 1.0),
    );
    placed.push(Placed {
        part: PIPE,
        place,
        footprint: Rect2::from_xywh(at.x - radius, at.y - radius, radius * 2.0, radius * 2.0),
        height: deck,
        tall: PIPE_RISE,
    });
}

/// A cable laid on the deck between two points of her plan, a fathom at a time, the last drawn
/// short.
fn cable(placed: &mut Vec<Placed>, from: Vec2, to: Vec2, deck: f64) {
    let length = from.distance_to(to);
    if length <= 1e-6 {
        return;
    }
    let along = (to - from) / length;
    let outward = Vec2::new(along.y, -along.x);
    let whole = (length / FATHOM).floor() as i32;
    let rest = length - whole as f64 * FATHOM;
    for index in 0..=whole {
        let reach = if index < whole { FATHOM } else { rest };
        if reach < 0.05 {
            continue;
        }
        let at = from + along * (index as f64 * FATHOM);
        let place = stand_scaled(
            axes::point_of(at.x, deck, at.y),
            way(along),
            way(outward),
            GVec3::Y,
            GVec3::new((reach / FATHOM) as f32, 1.0, 1.0),
        );
        placed.push(Placed {
            part: CHAIN,
            place,
            footprint: boxed(at, at + along * reach).grow(CHAIN_HALF),
            height: deck,
            tall: CHAIN_TALL,
        });
    }
}

fn moorings(
    layout: &ShipLayout,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    deck: &EndDeck,
    toward: f64,
    placed: &mut Vec<Placed>,
    kept: &[Rect2],
) {
    let end = if toward > 0.0 {
        deck.spread.end().x
    } else {
        deck.spread.position.x
    };
    for side in [-1.0, 1.0] {
        for step in 0..BITTS_TRIES {
            let x = end - toward * (BITTS_FROM_END + BITTS_STEP * step as f64);
            let edge = edge(deck, x, side);
            if edge.is_nan() {
                continue;
            }
            let bitts = Vec2::new(x, edge - side * BITTS_IN);
            let footprint = moved(bitts_box(), bitts, 1.0);
            if !fits(layout, indoors, deck, footprint, BITTS_TALL, placed, kept) {
                continue;
            }
            let forward = Vec2::new(1.0, 0.0);
            placed.push(Placed {
                part: BITTS,
                place: stand(
                    axes::point_of(bitts.x, deck.height, bitts.y),
                    way(forward),
                    way(Vec2::new(0.0, -1.0)),
                    GVec3::Y,
                ),
                footprint,
                height: deck.height,
                tall: BITTS_TALL,
            });

            // Its end led toward the bitts: forward at her bow, aft at her stern.
            let coil = Vec2::new(x - toward * COIL_ALONG, edge - side * COIL_IN);
            let coiled = moved(coil_box(), coil, toward);
            if fits(layout, indoors, deck, coiled, COIL_TALL, placed, kept) {
                let lead = Vec2::new(toward, 0.0);
                let place = stand(
                    axes::point_of(coil.x, deck.height, coil.y),
                    way(lead),
                    way(Vec2::new(lead.y, -lead.x)),
                    GVec3::Y,
                );
                placed.push(Placed {
                    part: COIL,
                    place,
                    footprint: coiled,
                    height: deck.height,
                    tall: COIL_TALL,
                });
            }
            break;
        }
    }
}

/// Her side's line on a side along a pair of bitts at x: the furthest in the deck reaches over
/// its length; NaN where it does not.
fn edge(deck: &EndDeck, x: f64, side: f64) -> f64 {
    let (Some(fore), Some(aft)) = (
        deck.across(x + bitts_box().end().x),
        deck.across(x + bitts_box().position.x),
    ) else {
        return f64::NAN;
    };
    if side > 0.0 {
        fore.1.min(aft.1)
    } else {
        fore.0.max(aft.0)
    }
}

fn fits(
    layout: &ShipLayout,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    deck: &EndDeck,
    area: Rect2,
    tall: f64,
    placed: &[Placed],
    kept: &[Rect2],
) -> bool {
    let middle = area.get_center();
    if !deck.bare(layout, area, tall)
        || indoors
            .is_some_and(|indoors| indoors(axes::point_of(middle.x, deck.height + tall, middle.y)))
    {
        return false;
    }
    if kept.iter().any(|rect| rect.intersects(area, false)) {
        return false;
    }
    if placed.iter().any(|other| {
        other.part != PIPE && other.part != CHAIN && other.footprint.intersects(area, false)
    }) {
        return false;
    }
    let room = area.grow(CLEAR_OF);
    if layout.spawns.iter().any(|spawn| {
        (spawn.y - deck.height).abs() < 1e-4 && room.has_point(Vec2::new(spawn.x, spawn.z))
    }) {
        return false;
    }
    !layout.ladders.iter().any(|ladder| {
        let rungs = boxed(ladder.from, ladder.to).grow(end_deck::SLIVER);
        (layout.platforms[ladder.platform as usize].height - deck.height).abs() < 1e-4
            && room.intersects(rungs, false)
    })
}

/// A box about a pivot moved to a point of her plan, turned half round where toward is aft.
fn moved(the_box: Rect2, at: Vec2, toward: f64) -> Rect2 {
    let turned = if toward > 0.0 {
        the_box
    } else {
        Rect2::from_xywh(
            -the_box.end().x,
            -the_box.end().y,
            the_box.size.x,
            the_box.size.y,
        )
    };
    Rect2::from_xywh(
        at.x + turned.position.x,
        at.y + turned.position.y,
        turned.size.x,
        turned.size.y,
    )
}

fn boxed(a: Vec2, b: Vec2) -> Rect2 {
    Rect2::from_xywh(
        a.x.min(b.x),
        a.y.min(b.y),
        (a.x - b.x).abs(),
        (a.y - b.y).abs(),
    )
}
