//! The beams under a deck that shelters an open one: her promenades' deckheads (ADR 0385).

use crate::axes;
use crate::bulwark::OVERHEAD;
use crate::deckhead_beams::{self, Beam, Make};
use crate::drawn_apart::DrawnApart;
use crate::paint::ShipPaint;
use crate::ship_drawing::DECK_THICKNESS;
use crate::ship_looks;
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;

/// Her frames stood 36 inches apart.
pub const EVERY: f64 = 0.9144;
pub const DEEP: f64 = 0.15;
/// How finely the way across is asked whether it is in the open, and the shortest beam drawn.
const STEP: f64 = 0.1;
const SHORTEST: f64 = 0.6;

/// Over the decks her looks plate, wherever `indoors` says the air under the deck above is open.
pub fn of(
    layout: &ShipLayout,
    indoors: &dyn Fn(Vec3) -> bool,
    apart: Option<&DrawnApart>,
) -> Vec<Beam> {
    let mut beams = Vec::new();
    let Some(looks) = ship_looks::of(&layout.resource_name).bulwarks.as_ref() else {
        return beams;
    };
    for stretch in looks.plated {
        let near = |p: &ShipPlatform| {
            p.area.position.x < stretch.to && p.area.end().x > stretch.from && !p.name.is_empty()
        };
        let floors: Vec<&ShipPlatform> = layout
            .platforms
            .iter()
            .filter(|p| p.name == stretch.deck && near(p))
            .collect();
        let Some(floor) = floors.first().map(|p| p.height) else {
            continue;
        };
        let heads: Vec<&ShipPlatform> = layout
            .platforms
            .iter()
            .enumerate()
            .filter(|(index, p)| {
                OVERHEAD.contains(&(p.height - floor))
                    && near(p)
                    && apart.is_none_or(|apart| !apart.platforms.contains(index))
            })
            .map(|(_, p)| p)
            .collect();
        let frames = (stretch.from / EVERY).ceil() as i64..=(stretch.to / EVERY).floor() as i64;
        for frame in frames {
            across(frame as f64 * EVERY, &floors, &heads, indoors, &mut beams);
        }
    }
    beams
}

fn across(
    x: f64,
    floors: &[&ShipPlatform],
    heads: &[&ShipPlatform],
    indoors: &dyn Fn(Vec3) -> bool,
    beams: &mut Vec<Beam>,
) {
    let on = |of: &[&ShipPlatform]| -> Vec<Rect2> {
        let here = |p: &&&ShipPlatform| p.area.position.x <= x && x <= p.area.end().x;
        of.iter().filter(here).map(|p| p.area).collect()
    };
    let decks = on(floors);
    let shelters: Vec<&&ShipPlatform> = heads
        .iter()
        .filter(|p| p.area.position.x <= x && x <= p.area.end().x)
        .collect();
    let held = |z: f64| -> Option<f64> {
        let under = |area: &Rect2| area.position.y <= z && z <= area.end().y;
        if !decks.iter().any(under) {
            return None;
        }
        let top = shelters
            .iter()
            .filter(|p| under(&p.area))
            .map(|p| p.height)
            .min_by(f64::total_cmp)?;
        (!indoors(axes::point_of(x, top - 2.0 * DEEP - STEP, z))).then_some(top)
    };
    let least = decks.iter().map(|a| a.position.y).fold(f64::MAX, f64::min);
    let most = decks.iter().map(|a| a.end().y).fold(f64::MIN, f64::max);
    let steps = ((most - least) / STEP).ceil().max(0.0) as usize;
    let mut run: Option<(f64, f64)> = None;
    for step in 0..=steps + 1 {
        let z = least + step as f64 * STEP;
        let top = (z <= most).then(|| held(z)).flatten();
        if run.map(|(_, top)| top) == top {
            continue;
        }
        if let Some((from, over)) = run.take() {
            let to = z - STEP;
            if to - from >= SHORTEST {
                beams.push(beam(x, [from, to], over));
            }
        }
        run = top.map(|top| (z, top));
    }
}

fn beam(x: f64, [from, to]: [f64; 2], deck: f64) -> Beam {
    let half = deckhead_beams::width(Make::Steel) * 0.5;
    let top = deck - DECK_THICKNESS as f64;
    Beam {
        area: Rect2::from_xywh(x - half, from, half * 2.0, to - from),
        top,
        bottom: top - DEEP,
        make: Make::Steel,
        paint: ShipPaint::House,
        room: 0,
    }
}
