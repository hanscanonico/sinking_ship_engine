//! Floor no way leads to, that a body falls to or looks over a railing at (ADR 0412).

use crate::common;

use common::bots::graph_of;
use common::deck;
use sim::ai::WalkGraph;
use sim::eye_clearance::EYE_HEIGHT;
use sim::ship_blocker::BlockerShape;
use sim::sim_math::SimMath;
use sim::surfaces::ObstacleBody;
use sim::{BrawlRules, Rect2, ShipBlocker, ShipLayout, Surfaces, Vec2, Vec3};
use std::sync::Arc;

/// Metres between the points tried; the least piece told of, in square metres.
const APART: f64 = 0.125;
const LEAST: f64 = 0.5;

/// A point this near a way's line stands at it.
const AT_A_WAY: f64 = 0.5;

/// A casing's walls reach the deck over them, or this high where none is lower: less is a machine.
const STOREY: f64 = 2.6;
const ROUNDED: f64 = 0.05;

/// How much less than a body's radius a snug one's is.
const SNUG: f64 = 0.95;

/// Metres past a body's radius that leave its eye at the wall's face.
const PINNED: f64 = 0.05;

const FLEET: [&str; 7] = [
    "barque",
    "ferry",
    "freighter",
    "steamer",
    "titanic",
    "trawler",
    "tug",
];

#[derive(Clone, Copy, PartialEq)]
enum Point {
    Held,
    Railed,
    Free,
}

struct Floor {
    height: f64,
    rooms: Vec<Rect2>,
    low: Vec2,
    columns: usize,
    points: Vec<Point>,
}

impl Floor {
    fn of(layout: &ShipLayout, surfaces: &Surfaces, rules: &BrawlRules, height: f64) -> Floor {
        let rooms = layout.rooms.iter();
        let rooms = rooms.filter(|room| !room.crawl_space && room.floor_height == height);
        let rooms: Vec<Rect2> = rooms.map(|room| room.area).collect();
        let whole = rooms.iter().copied().reduce(|a, b| a.merge(b)).unwrap();
        let columns = (whole.size.x / APART) as usize + 1;
        let rows = (whole.size.y / APART) as usize + 1;
        let mut floor = Floor {
            height,
            rooms,
            low: whole.position,
            columns,
            points: vec![Point::Held; columns * rows],
        };
        for area in floor.rooms.clone() {
            let from = (area.position - floor.low) / APART;
            let to = (area.end() - floor.low) / APART;
            for row in from.y.ceil() as usize..=to.y as usize {
                for column in from.x.ceil() as usize..=to.x as usize {
                    let index = row * columns + column;
                    floor.points[index] = floor.point(surfaces, rules, index);
                }
            }
        }

        floor
    }

    fn at(&self, index: usize) -> Vec2 {
        let (row, column) = (index / self.columns, index % self.columns);
        self.low + Vec2::new(column as f64, row as f64) * APART
    }

    fn point(&self, surfaces: &Surfaces, rules: &BrawlRules, index: usize) -> Point {
        let at = self.at(index);
        let at = Vec3::new(at.x, self.height, at.y);
        let on = surfaces.under(at, rules.step_height, Surfaces::NONE);
        let level = on != Surfaces::NONE && surfaces.height_at(on, at) == self.height;
        let radius = rules.body_radius * SNUG;
        let body = ObstacleBody {
            ship_point: at,
            radius,
            body_height: rules.body_height,
            step: rules.step_height,
            except_prop: Surfaces::NONE,
            crawl_height: rules.crawl_height,
            crawl_reach: -1.0,
            there: false,
        };
        if !level || surfaces.any_obstacle(&body) {
            Point::Held
        } else if surfaces.any_rail(at, radius, on, rules.step_height, rules.railing_height) {
            Point::Railed
        } else {
            Point::Free
        }
    }

    fn beside(&self, index: usize) -> impl Iterator<Item = usize> {
        let (column, columns, count) = (index % self.columns, self.columns, self.points.len());
        [
            (column > 0).then(|| index - 1),
            (column + 1 < columns).then_some(index + 1),
            index.checked_sub(columns),
            Some(index + columns).filter(|&next| next < count),
        ]
        .into_iter()
        .flatten()
    }

    /// The free points walked to from those already in the piece.
    fn spread(&self, mut piece: Vec<usize>, seen: &mut [bool]) -> Vec<usize> {
        let mut next = 0;
        while let Some(&index) = piece.get(next) {
            next += 1;
            for beside in self.beside(index) {
                if self.points[beside] == Point::Free && !seen[beside] {
                    seen[beside] = true;
                    piece.push(beside);
                }
            }
        }

        piece
    }

    /// The pieces of it no way of hers leads to.
    fn shut_off(&self, graph: &WalkGraph) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.points.len()];
        let mut led_to = Vec::new();
        for way in graph.portals() {
            for end in [way.entry, way.exit] {
                if (end.y - self.height).abs() > AT_A_WAY {
                    continue;
                }

                let end = Vec2::new(end.x, end.z);
                let across = Vec2::new(-way.along.y, way.along.x);
                let reach = Vec2::new(1.0, 1.0) * (way.half_width + AT_A_WAY);
                for index in self.within(Rect2::new(end - reach, reach * 2.0)) {
                    let off = self.at(index) - end;
                    let aside = SimMath::clamp(off.dot(across), -way.half_width, way.half_width);
                    let near = (off - across * aside).length() < AT_A_WAY;
                    if near && self.points[index] == Point::Free && !seen[index] {
                        seen[index] = true;
                        led_to.push(index);
                    }
                }
            }
        }

        self.spread(led_to, &mut seen);
        let mut pieces = Vec::new();
        for index in 0..self.points.len() {
            if self.points[index] == Point::Free && !seen[index] {
                seen[index] = true;
                pieces.push(self.spread(vec![index], &mut seen));
            }
        }

        pieces.retain(|piece| piece.len() as f64 * APART * APART >= LEAST);
        pieces
    }

    fn within(&self, area: Rect2) -> Vec<usize> {
        let rows = self.points.len() / self.columns;
        let span = |from: f64, to: f64, most: usize| {
            let first = SimMath::clamp((from / APART).ceil(), 0.0, most as f64) as usize;
            first..(SimMath::clamp(to / APART + 1.0, 0.0, most as f64) as usize)
        };
        let (from, to) = (area.position - self.low, area.end() - self.low);
        let columns = span(from.x, to.x, self.columns);
        span(from.y, to.y, rows)
            .flat_map(|row| columns.clone().map(move |column| (row, column)))
            .map(|(row, column)| row * self.columns + column)
            .collect()
    }

    /// Walled in up to the deck over it, no railing at its edge.
    fn cased(&self, layout: &ShipLayout, rules: &BrawlRules, piece: &[usize]) -> bool {
        let railed = |&index: &usize| {
            let mut beside = self.beside(index);
            beside.any(|at| self.points[at] == Point::Railed)
        };
        let middle = self.at(piece[piece.len() / 2]);
        let room = |at: Vec2| self.rooms.iter().position(|area| area.has_point(at));
        let decks = layout.platforms.iter();
        let deck_over = decks
            .filter(|deck| deck.contains(middle.x, middle.y))
            .map(|deck| deck.height - self.height)
            .filter(|&over| over > rules.body_height)
            .fold(STOREY, SimMath::min);
        let looked_over = |blocker: &ShipBlocker| {
            let round = Vec2::new(blocker.radius, blocker.radius);
            let plan = match blocker.shape {
                BlockerShape::Box => blocker.area,
                BlockerShape::Cylinder => Rect2::new(blocker.centre - round, round * 2.0),
            };
            let (foot, head) = (blocker.bottom - self.height, blocker.top - self.height);
            let low = head > rules.step_height && head < deck_over - ROUNDED;
            let about = plan.grow(rules.body_radius + APART);
            low && foot < rules.body_height
                && blocker.prop < 0
                && room(plan.get_center()) == room(middle)
                && piece.iter().any(|&index| about.has_point(self.at(index)))
        };
        !piece.iter().any(railed) && !layout.blockers.iter().any(looked_over)
    }
}

#[test]
fn the_only_floor_no_way_leads_to_is_in_her_casings() {
    let layout = Arc::new(deck::layout("titanic"));
    let rules = deck::rules();
    let graph = graph_of(&layout);
    let graph = graph.borrow();
    let surfaces = graph.surfaces();
    let surfaces = surfaces.borrow();
    let rooms = layout.rooms.iter().filter(|room| !room.crawl_space);
    let mut heights: Vec<f64> = rooms.map(|room| room.floor_height).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    let (mut cased, mut shown) = (0, Vec::new());
    for height in heights {
        let floor = Floor::of(&layout, &surfaces, &rules, height);
        for piece in floor.shut_off(&graph) {
            if floor.cased(&layout, &rules, &piece) {
                cased += 1;
                continue;
            }

            let square = piece.len() as f64 * APART * APART;
            let middle = floor.at(piece[piece.len() / 2]);
            shown.push(format!("{square:.1} m² on {height} about {middle:?}"));
        }
    }

    assert!(cased > 0, "her funnels' casings stand on her decks");
    assert!(shown.is_empty(), "shut off: {}", shown.join(", "));
}

/// A railing outdoes a wall (ADR 0415): thrown over one, a body was held with its eye in the wall.
#[test]
fn no_railing_indoors_holds_a_body_into_a_wall() {
    let rules = deck::rules();
    let held = rules.body_radius + 1e-6;
    let mut pinned = Vec::new();
    for name in FLEET {
        let layout = deck::layout(name);
        for railing in &layout.railings {
            let deck = &layout.platforms[railing.platform as usize];
            let eye = deck.height + EYE_HEIGHT;
            let boxes = layout.blockers.iter();
            let boxes = boxes.filter(|b| b.shape == BlockerShape::Box && b.prop < 0);
            let walls: Vec<Rect2> = boxes
                .filter(|wall| wall.bottom < eye && wall.top > eye)
                .map(|wall| wall.area)
                .collect();
            let walled = |at: Vec2| walls.iter().any(|wall| wall.has_point(at));
            let along = (railing.to - railing.from).normalized();
            let middle = (railing.from + railing.to) * 0.5;
            for out in [Vec2::new(-along.y, along.x), Vec2::new(along.y, -along.x)] {
                let strip = middle + out * (held * 0.5);
                let foot = Vec3::new(strip.x, deck.height, strip.y);
                if deck.contains(strip.x, strip.y)
                    && layout.room_at(foot, rules.step_height) >= 0
                    && !walled(middle + out * held)
                    && walled(middle + out * (held + PINNED))
                {
                    pinned.push(format!("{name} at {foot:?}"));
                }
            }
        }
    }

    assert!(pinned.is_empty(), "pinned: {}", pinned.join(", "));
}
