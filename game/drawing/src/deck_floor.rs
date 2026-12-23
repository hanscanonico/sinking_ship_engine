//! One deck's floor in squares: what of it walls shut in, with no way up, down or out (ADR 0412).

use crate::furnishing;
use crate::room_walls;
use crate::stair_steps::plan_between;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;

const SQUARE: f64 = 0.1;

/// Walls are thickened by this either side: a crack no body passes is no way.
const CRACK: f64 = 0.12;

/// Floors this near in height are one floor, a step or a few between them.
const STEPS: f64 = 0.51;

/// What stands on the floor from under the first height over it to over the second is a wall.
const WALLED: (f64, f64) = (1.0, 1.3);

/// Floor this near a stair's plan, a ladder's foot and a lift's gate is led to by it.
const BY_A_STAIR: f64 = 0.2;
const BY_A_LADDER: f64 = 1.2;
const BY_A_GATE: f64 = 2.2;

const NO_FLOOR: usize = usize::MAX;

pub(crate) struct DeckFloor {
    origin: Vec2,
    columns: usize,
    rows: usize,
    /// Per square, the stretch of floor it is of.
    stretch: Vec<usize>,
    /// Per stretch.
    led_to: Vec<bool>,
}

impl DeckFloor {
    pub(crate) fn of(layout: &ShipLayout, height: f64) -> DeckFloor {
        let decks: Vec<Rect2> = layout
            .platforms
            .iter()
            .filter(|deck| (deck.height - height).abs() <= STEPS)
            .map(|deck| deck.area)
            .collect();
        let ways = ways(layout, height);
        let whole = decks
            .iter()
            .chain(&ways)
            .copied()
            .reduce(|a, b| a.merge(b))
            .unwrap_or_default();
        let mut floor = DeckFloor {
            origin: whole.position,
            columns: (whole.size.x / SQUARE).ceil() as usize,
            rows: (whole.size.y / SQUARE).ceil() as usize,
            stretch: Vec::new(),
            led_to: Vec::new(),
        };
        let mut open = vec![false; floor.columns * floor.rows];
        for area in decks.iter().chain(&ways) {
            floor.mark(&mut open, *area, true);
        }
        for blocker in &layout.blockers {
            let walls = blocker.bottom < height + WALLED.0 && blocker.top > height + WALLED.1;
            if walls && !furnishing::is_furnished(blocker) {
                floor.mark(&mut open, room_walls::plan_of(blocker).grow(CRACK), false);
            }
        }
        floor.spread(&open);
        let mut led = vec![false; open.len()];
        for area in &ways {
            floor.mark(&mut led, *area, true);
        }
        for (square, _) in led.iter().enumerate().filter(|(_, &led)| led) {
            if floor.stretch[square] != NO_FLOOR {
                floor.led_to[floor.stretch[square]] = true;
            }
        }
        floor
    }

    /// Whether all the floor at a point is shut in; where there is none, nothing is said.
    pub(crate) fn shuts_in(&self, at: Vec2) -> bool {
        let off = (at - self.origin) / SQUARE;
        let (column, row) = (off.x.floor() as i64, off.y.floor() as i64);
        let mut shut = false;
        for (across, along) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
            let (column, row) = (column + across, row + along);
            let inside =
                (0..self.columns as i64).contains(&column) && (0..self.rows as i64).contains(&row);
            if !inside {
                continue;
            }
            let stretch = self.stretch[row as usize * self.columns + column as usize];
            if stretch == NO_FLOOR {
                continue;
            }
            if self.led_to[stretch] {
                return false;
            }
            shut = true;
        }
        shut
    }

    /// Every square whose middle lies in the area.
    fn mark(&self, squares: &mut [bool], area: Rect2, as_: bool) {
        let within = |from: f64, to: f64, most: usize| {
            let first = (from / SQUARE - 0.5).ceil().max(0.0) as usize;
            let past = (to / SQUARE + 0.5).floor().max(0.0) as usize;
            first..past.min(most)
        };
        let (from, to) = (area.position - self.origin, area.end() - self.origin);
        let columns = within(from.x, to.x, self.columns);
        if columns.is_empty() {
            return;
        }
        for row in within(from.y, to.y, self.rows) {
            let start = row * self.columns;
            squares[start + columns.start..start + columns.end].fill(as_);
        }
    }

    fn spread(&mut self, open: &[bool]) {
        self.stretch = vec![NO_FLOOR; open.len()];
        let mut queue = Vec::new();
        for start in 0..open.len() {
            if !open[start] || self.stretch[start] != NO_FLOOR {
                continue;
            }
            let stretch = self.led_to.len();
            self.led_to.push(false);
            self.stretch[start] = stretch;
            queue.push(start);
            while let Some(square) = queue.pop() {
                let (column, row) = (square % self.columns, square / self.columns);
                let beside = [
                    (column > 0).then(|| square - 1),
                    (column + 1 < self.columns).then(|| square + 1),
                    (row > 0).then(|| square - self.columns),
                    (row + 1 < self.rows).then(|| square + self.columns),
                ];
                for other in beside.into_iter().flatten() {
                    if open[other] && self.stretch[other] == NO_FLOOR {
                        self.stretch[other] = stretch;
                        queue.push(other);
                    }
                }
            }
        }
    }
}

/// Where a body comes onto a deck: by a stair, a ladder, a lift or a hatch, or as a match begins.
fn ways(layout: &ShipLayout, height: f64) -> Vec<Rect2> {
    let about = |at: Vec2, reach: Vec2| Rect2::new(at - reach, reach * 2.0);
    let stairs = layout
        .ramps
        .iter()
        .filter_map(|ramp| plan_between(ramp, height - STEPS, height + STEPS));
    let ladders = layout.ladders.iter().filter(|ladder| {
        let deck = layout.platforms.get(ladder.platform as usize);
        deck.is_some_and(|deck| deck.height > height - SQUARE)
    });
    let hatches = layout.structure.iter().flat_map(|structure| {
        structure.openings.iter().filter(|opening| {
            matches!(opening.kind, OpeningKind::Hatch | OpeningKind::Stairwell)
                && (opening.centre.y - height).abs() < STEPS
        })
    });
    let middle = |a: Vec2, b: Vec2| (a + b) * 0.5;
    stairs
        .map(|end| end.grow(BY_A_STAIR))
        .chain(ladders.map(|ladder| {
            let reach = Vec2::new(BY_A_LADDER, BY_A_LADDER);
            about(middle(ladder.from, ladder.to), reach)
        }))
        .chain(layout.lifts.iter().map(|lift| {
            let reach = Vec2::new(BY_A_GATE, BY_A_LADDER);
            about(middle(lift.from, lift.to), reach)
        }))
        .chain(hatches.map(|opening| {
            let (centre, size) = (opening.centre, opening.size);
            about(
                Vec2::new(centre.x, centre.z),
                Vec2::new(size.x, size.z) * 0.5,
            )
        }))
        .chain(
            layout
                .spawns
                .iter()
                .filter(|spawn| (spawn.y - height).abs() < STEPS)
                .map(|spawn| Rect2::new(Vec2::new(spawn.x, spawn.z), Vec2::ZERO).grow(SQUARE)),
        )
        .collect()
}
