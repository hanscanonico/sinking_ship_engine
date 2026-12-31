//! Her shell as drawn, in the sim's (z, y) section plane: nothing here goes through `axes`.

use crate::masts;
use crate::ship_looks::{self, FrameLooks, ShipLooks, WhiteLine};
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::sim_math::SimMath;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use std::collections::HashMap;
use std::f64::consts::PI;

/// Drawing only: the sim's own answer is ShipStructure.HalfBreadth.
#[derive(Clone, Debug)]
pub struct HullShape {
    pub stations: Vec<f64>,
    /// Per side (0 starboard, 1 port) and station, the line up it in (z, y), keel to sheer.
    pub lines: [Vec<Vec<Vec2>>; 2],
    /// Her end where her hull parted: drawn open, no counter, stem or plating, her rooms showing.
    pub torn_aft: bool,
    pub torn_fore: bool,

    /// A height further past these than BEYOND is not walked up the line.
    lowest: [Vec<f64>; 2],
    highest: [Vec<f64>; 2],
    waterline: f64,
    counter: bool,
    decks: Vec<ShipPlatform>,
    /// Keyed by the station's bits.
    bulwarks: HashMap<u64, f64>,
    clipper: bool,
    stem_head: f64,
    stem_from: f64,
    stem_to: f64,
    forefoot: f64,
    /// Her paint's `u` at each station of her stern's round in plan, aft to fore; empty if none.
    round_u: Vec<(f64, f64)>,
}

/// Two heights, or two breadths, this close are one.
pub const LEVEL: f64 = 1e-3;

/// Share of the way out to the inboard section's sheer a lifted end section flares.
pub const FLARE: f64 = 0.25;

/// Stations her stern rounds in by under a counter: a quarter circle in plan.
pub(crate) const ROUND_STEPS: usize = 10;

/// Far more than a product of two of a line's rises rounds to nothing.
const BEYOND: f64 = 1e-9;

/// Her waterlines are faired this far in from each end, or FAIR_SHARE of her length if more.
pub(crate) const FAIR_RUN: f64 = 4.0;
pub(crate) const FAIR_SHARE: f64 = 0.1;

/// Her counter's underside stands at least the deck's own depth under it.
pub(crate) const DECK_DEPTH: f64 = 0.3;

/// Over her data's sheer, no higher than her poop's and forecastle's.
pub const SAIL_BULWARK: f64 = 0.9;

/// Her stern's round in plan ends where her breadth leans out no more than this a metre.
pub(crate) const ROUND_FLAT: f64 = 0.25;

/// Her counter's run in from her transom, and her taffrail's depth under her sheer there.
pub(crate) const COUNTER_RUN: f64 = 3.5;
pub(crate) const TAFFRAIL: f64 = 1.0;

/// How much narrower her counter is at its foot than at her sheer, at her taffrail.
pub(crate) const BOWL: f64 = 0.85;

/// Her forefoot's start aft of her stem, and her stem's sweep (a power over 1).
pub(crate) const BOW_RUN: f64 = 3.2;
pub(crate) const SWEEP: f64 = 1.3;

/// Her stem's edge's depth under her sheer at her stemhead.
pub(crate) const STEMHEAD: f64 = 0.15;

pub(crate) const END_STEP: f64 = 0.4;

/// A counter runs COUNTER_RUN on a ship this long, in proportion if shorter, at least OVERHANG.
pub const REACH: f64 = 40.0;
pub(crate) const OVERHANG: f64 = 0.03;

/// Her taffrail's least height over her waterline, no higher than her lowest deck over it.
pub(crate) const CLEARANCE: f64 = 0.5;

/// Her counter's underside rises at most this much a metre aft of a deck over it.
pub(crate) const RISE: f64 = 2.5;

/// Where its rounded bottom meets her side, as a share of counter underside to sheer.
pub(crate) const KNEE: f64 = 0.6;

const BILGE: usize = 8;

/// A C# `SortedSet<double>`'s order: ascending, each value once.
fn sorted_set(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values.dedup();
    values
}

impl HullShape {
    /// `plain`: as her data's sections have her, ends only lifted and her counter rounded in plan.
    pub fn new(
        structure: &ShipStructure,
        sail: bool,
        plain: bool,
        decks: Option<&[ShipPlatform]>,
    ) -> HullShape {
        HullShape::framed(structure, sail, plain, decks, None)
    }

    fn framed(
        structure: &ShipStructure,
        sail: bool,
        plain: bool,
        decks: Option<&[ShipPlatform]>,
        looks: Option<&ShipLooks>,
    ) -> HullShape {
        let frame = looks.and_then(|looks| looks.stern_frame.as_ref());
        let white = looks.and_then(|looks| looks.scheme.white_line);
        let mut shape = HullShape {
            stations: Vec::new(),
            lines: [Vec::new(), Vec::new()],
            torn_aft: false,
            torn_fore: false,
            lowest: [Vec::new(), Vec::new()],
            highest: [Vec::new(), Vec::new()],
            waterline: structure.waterline_y,
            counter: decks.is_some(),
            decks: decks.map(<[ShipPlatform]>::to_vec).unwrap_or_default(),
            bulwarks: HashMap::new(),
            clipper: false,
            stem_head: f64::NAN,
            stem_from: 0.0,
            stem_to: 0.0,
            forefoot: 0.0,
            round_u: Vec::new(),
        };
        let sections = &structure.sections;
        let first = &sections[0];
        let last = &sections[sections.len() - 1];
        let aft_end = first.x - first.length * 0.5;
        let fore_end = last.x + last.length * 0.5;
        for opening in &structure.openings {
            if opening.kind == OpeningKind::Torn {
                shape.torn_aft |= (opening.centre.x - aft_end).abs() < LEVEL;
                shape.torn_fore |= (opening.centre.x - fore_end).abs() < LEVEL;
            }
        }

        for side in 0..2 {
            let way = if side == 0 { 1.0 } else { -1.0 };
            let mut lines: Vec<Vec<Vec2>> = sections
                .iter()
                .map(|s| Self::side(&s.outline, way))
                .collect();
            let counter = lift(&mut lines, way) && !shape.torn_aft;
            for step in 0..(if counter { ROUND_STEPS } else { 1 }) {
                let turn = PI * 0.5 * step as f64 / ROUND_STEPS as f64;
                let share = if counter { 1.0 - turn.cos() } else { 0.0 };
                if side == 0 {
                    shape.stations.push(aft_end + (first.x - aft_end) * share);
                }

                let round = if counter && !plain {
                    rounded(
                        &lines[0],
                        &lines[0],
                        KNEE * (top(&lines[0]) - lines[0][0].y) * (1.0 - share),
                    )
                } else {
                    lines[0].clone()
                };
                shape.lines[side].push(narrowed(&round, if counter { turn.sin() } else { 1.0 }));
            }

            for (index, section) in sections.iter().enumerate() {
                if side == 0 {
                    shape.stations.push(section.x);
                }
                shape.lines[side].push(lines[index].clone());
            }

            if side == 0 {
                shape.stations.push(fore_end);
            }
            let fore_share = if shape.torn_fore { 1.0 } else { 0.0 };
            let stem = narrowed(&lines[sections.len() - 1], fore_share);
            let own = plain || sail || shape.torn_fore || frame.is_some() || sections.len() < 2;
            shape.lines[side].push(if own {
                stem
            } else {
                // Her stem goes on at the rake of her last sections' feet, not down in a box.
                let feet = [2, 1].map(|back| {
                    let at = sections.len() - back;
                    Vec2::new(sections[at].x, lines[at][0].y)
                });
                let rake = (feet[1].y - feet[0].y) / (feet[1].x - feet[0].x);
                cut(&stem, feet[1].y + rake.max(0.0) * (fore_end - feet[1].x))
            });
        }

        if !plain && sail {
            shape.sail();
        } else if !plain {
            shape.faired(frame.is_some());
            match frame.filter(|_| !shape.torn_aft) {
                Some(frame) => shape.own_counter(frame, white),
                None if shape.counter => shape.counter(),
                None => {}
            }
        }

        // Kept for what she is asked at every point sorted indoors or out.
        for side in 0..2 {
            let count = shape.lines[side].len();
            shape.lowest[side] = Vec::with_capacity(count);
            shape.highest[side] = Vec::with_capacity(count);
            for line in &shape.lines[side] {
                let mut lowest = f64::INFINITY;
                let mut highest = f64::NEG_INFINITY;
                for point in line {
                    lowest = lowest.min(point.y);
                    highest = highest.max(point.y);
                }
                shape.lowest[side].push(lowest);
                shape.highest[side].push(highest);
            }
        }
        shape.round_u = shape.rounds_in(frame.is_some());
        shape
    }

    /// Round her sheer, so what is painted across her counter is as broad as along her side.
    fn rounds_in(&self, framed: bool) -> Vec<(f64, f64)> {
        if self.torn_aft || self.stations.len() < 2 {
            return Vec::new();
        }
        let breadth = |station: usize| {
            0.5 * (widest(&self.lines[0][station]) + widest(&self.lines[1][station]))
        };
        let mut last = 0;
        if framed {
            // Past the flat across her very end, where two stations are as broad.
            while last + 1 < self.stations.len() && breadth(last + 1) - breadth(0) < LEVEL {
                last += 1;
            }
        } else if breadth(0) > LEVEL {
            return Vec::new();
        }
        while last + 1 < self.stations.len() {
            let run = self.stations[last + 1] - self.stations[last];
            let rise = breadth(last + 1) - breadth(last);
            if run > LEVEL && rise <= ROUND_FLAT * run {
                break;
            }
            last += 1;
        }
        if last == 0 {
            return Vec::new();
        }
        let mut u = vec![(self.stations[last], self.stations[last])];
        for station in (0..last).rev() {
            let run = self.stations[station + 1] - self.stations[station];
            let rise = breadth(station + 1) - breadth(station);
            let next = u[u.len() - 1].1;
            u.push((self.stations[station], next - run.hypot(rise)));
        }
        u.reverse();
        u
    }

    /// Her length, but round her stern where it rounds in to her centreline in plan (RoundsIn).
    pub fn paint_u(&self, x: f64) -> f64 {
        let round = &self.round_u;
        if round.is_empty() || x >= round[round.len() - 1].0 {
            return x;
        }
        if x <= round[0].0 {
            return round[0].1 - (round[0].0 - x);
        }
        for pair in round.windows(2) {
            let ((x0, u0), (x1, u1)) = (pair[0], pair[1]);
            if x <= x1 {
                let t = if x1 - x0 > 1e-12 {
                    (x - x0) / (x1 - x0)
                } else {
                    1.0
                };
                return u0 + (u1 - u0) * t;
            }
        }
        x
    }

    /// Where a name across her rounded counter is centred; None where her stern does not close.
    pub fn stern_u(&self) -> Option<f64> {
        self.round_u.first().map(|&(_, u)| u)
    }

    /// Either side, round her sheer in plan; 0 where her stern does not close.
    pub fn round_reach(&self) -> f64 {
        match (self.round_u.first(), self.round_u.last()) {
            (Some(first), Some(last)) => last.1 - first.1,
            _ => 0.0,
        }
    }

    pub fn of(layout: &ShipLayout) -> HullShape {
        HullShape::framed(
            layout
                .structure
                .as_ref()
                .expect("a layout with a structure"),
            masts::under_sail(layout),
            false,
            Some(&layout.platforms),
            Some(ship_looks::of(&layout.resource_name)),
        )
    }

    /// NaN without asking where the height is past the line's ends.
    fn line_at(&self, side: usize, station: usize, y: f64, way: i32) -> f64 {
        if y > self.highest[side][station] + BEYOND || y < self.lowest[side][station] - BEYOND {
            return f64::NAN;
        }
        Self::at(&self.lines[side][station], y, way as f64)
    }

    /// Never further out than the stations about them; `drawn`: her after lines stand as they are.
    fn faired(&mut self, drawn: bool) {
        let length = self.stations[self.stations.len() - 1] - self.stations[0];
        let run = FAIR_RUN.max(FAIR_SHARE * length);
        if !self.torn_fore {
            let last = self.stations.len() - 1;
            let mut start = last;
            while start > 0 && self.stations[start - 1] >= self.stations[last] - run {
                start -= 1;
            }
            let level = |line: &[Vec2]| line.len() > 2 && line[1].y - line[0].y < LEVEL;
            let mut raked = self.stations[last - 1];
            for station in (start..last).rev() {
                if level(&self.lines[0][station]) || level(&self.lines[1][station]) {
                    break;
                }
                raked = self.stations[station];
            }
            self.refine(start, last, true);
            // Cut off level, her raked stem would be as flat as a shelf: its foot runs to a V.
            for station in 0..self.stations.len() {
                if self.stations[station] > raked {
                    self.lines
                        .iter_mut()
                        .for_each(|side| sharpen(&mut side[station]));
                }
            }
        }

        if !self.torn_aft && !drawn {
            let mut end = 0;
            while end + 1 < self.stations.len() && self.stations[end + 1] <= self.stations[0] + run
            {
                end += 1;
            }
            self.refine(0, end, true);
        }
    }

    /// A station's length either way; infinity where none.
    fn deck(&self, x: f64) -> f64 {
        let mut lowest = f64::INFINITY;
        for deck in &self.decks {
            if deck.area.position.x <= x + END_STEP && deck.area.end().x >= x - END_STEP {
                lowest = lowest.min(deck.height);
            }
        }
        lowest
    }

    /// Inside her data's shell but the bulwark, so her decks, rails and rooms stay put.
    fn sail(&mut self) {
        let count = self.stations.len();

        // The waist: a side lower than her sheer both aft and fore of it.
        let tops: Vec<f64> = (0..count).map(|s| top(&self.lines[0][s])).collect();
        for station in 1..count.saturating_sub(1) {
            let mut aft_high = f64::NEG_INFINITY;
            let mut fore_high = f64::NEG_INFINITY;
            for (other, &t) in tops.iter().enumerate() {
                if other < station {
                    aft_high = aft_high.max(t);
                } else if other > station {
                    fore_high = fore_high.max(t);
                }
            }

            let raise = SAIL_BULWARK.min(aft_high.min(fore_high) - tops[station]);
            if raise <= LEVEL {
                continue;
            }

            self.bulwarks
                .insert(self.stations[station].to_bits(), raise);
            for side in 0..2 {
                let line = &mut self.lines[side][station];
                let last = line[line.len() - 1];
                line.push(Vec2::new(last.x, last.y + raise));
            }
        }

        self.counter();

        if !self.torn_fore {
            let mut last = self.stations.len() - 1;
            let mut start = last;
            while start > 0 && self.stations[start - 1] >= self.stations[last] - BOW_RUN {
                start -= 1;
            }

            if start < last {
                last = self.refine(start, last, false);
                let from = self.stations[start];
                let to = self.stations[last];
                let forefoot = self.lines[0][start][0].y;
                let head = top(&self.lines[0][last]) - STEMHEAD;
                self.clipper = true;
                self.stem_from = from;
                self.stem_to = to;
                self.forefoot = forefoot;
                self.stem_head = head;
                for station in start + 1..=last {
                    let u = (self.stations[station] - from) / (to - from);
                    let stem = forefoot + (head - forefoot) * u.powf(1.0 / SWEEP);
                    for side in 0..2 {
                        self.lines[side][station] = cut(&self.lines[side][station], stem);
                    }
                }
            }
        }
    }

    /// Inside her data's shell, a room under it brought in onto it (MeshBuilder.Fit).
    fn counter(&mut self) {
        if self.torn_aft || widest(&self.lines[0][0]) <= LEVEL {
            return;
        }
        let length = self.stations[self.stations.len() - 1] - self.stations[0];
        let run = (COUNTER_RUN * (length / REACH).min(1.0)).max(OVERHANG * length);
        let mut end = 0;
        while end + 1 < self.stations.len() && self.stations[end + 1] <= self.stations[0] + run {
            end += 1;
        }

        if end == 0 {
            return;
        }
        end = self.refine(0, end, false);
        let from = self.stations[0];
        let to = self.stations[end];

        // Under every deck forward by RISE a metre aft of it, so no fin stands aft of a deck.
        let mut tops = vec![0.0; end + 1];
        let mut cuts = vec![0.0; end + 1];
        let mut under = f64::INFINITY;
        for station in (0..=end).rev() {
            let t = (self.stations[station] - from) / (to - from);
            let top = top(&self.lines[0][station])
                .min(top(&self.lines[1][station]))
                .min(self.deck(self.stations[station]) - DECK_DEPTH);
            let foot = self.lines[0][station][0].y.min(self.lines[1][station][0].y);
            let taffrail = top.min((top - TAFFRAIL).max(self.waterline + CLEARANCE));
            let cut = top.min(foot + (foot.max(taffrail) - foot) * (1.0 - t * t).max(0.0).sqrt());
            under = if station == end {
                top
            } else {
                top.min(under + RISE * (self.stations[station + 1] - self.stations[station]))
            };
            tops[station] = top;
            cuts[station] = cut.min(under);
        }

        for station in 0..end {
            let t = (self.stations[station] - from) / (to - from);
            for side in 0..2 {
                let top = tops[station];
                let line = cornered(&self.lines[side][station], top);
                let foot = line[0].y;
                let cut_at = cuts[station];
                if cut_at <= foot + LEVEL {
                    continue;
                }

                let mut counter = rounded(
                    &cut(&line, cut_at),
                    &line,
                    KNEE * (top - cut_at) * (1.0 - t),
                );
                for point in counter.iter_mut() {
                    let low = if top - cut_at > LEVEL {
                        ((top - point.y) / (top - cut_at)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let narrow = 1.0 - BOWL * (1.0 - t) * low * low;
                    *point = Vec2::new(point.x * narrow, point.y);
                }

                self.lines[side][station] = counter;
            }
        }
    }

    /// Her counter as her data closes it, with stations where its paint and her aperture need them.
    fn own_counter(&mut self, frame: &FrameLooks, white: Option<WhiteLine>) {
        let gilt = white.map_or_else(Vec::new, |line| self.gilt_under(line));
        for x in frame.arch_stations().chain(gilt) {
            self.station_at(x);
        }
        for station in 0..self.stations.len() {
            if let Some(head) = frame.arch(self.stations[station]) {
                for side in &mut self.lines {
                    side[station] = cut(&side[station], head);
                }
            }
        }
    }

    /// Where her counter's underside and her stem come up through the gilt's edges under her white.
    fn gilt_under(&self, white: WhiteLine) -> Vec<f64> {
        let stations = &self.stations;
        let over = |station: usize, down: f64| {
            let edge = self.waterline + white.over_water(stations[station]) - down;
            self.lines[0][station][0].y - edge
        };
        let mut crossed = Vec::new();
        for down in [0.0, white.gilt] {
            for fore in 1..stations.len() {
                let (aft_over, fore_over) = (over(fore - 1, down), over(fore, down));
                if (aft_over > 0.0) != (fore_over > 0.0) {
                    let run = stations[fore] - stations[fore - 1];
                    crossed.push(stations[fore - 1] + run * aft_over / (aft_over - fore_over));
                }
            }
        }
        crossed
    }

    /// A station put in there between its neighbours, if none stands there.
    fn station_at(&mut self, x: f64) {
        let fore = self.fore(x);
        let (before, after) = (self.stations[fore - 1], self.stations[fore]);
        if x - before < LEVEL || after - x < LEVEL {
            return;
        }
        let share = (x - before) / (after - before);
        for side in &mut self.lines {
            let line = drawn_between(&side[fore - 1], &side[fore], share);
            side.insert(fore, line);
        }
        self.stations.insert(fore, x);
    }

    pub(crate) fn clipper(&self) -> bool {
        self.clipper
    }

    /// NaN for none.
    pub(crate) fn stem_head(&self) -> f64 {
        self.stem_head
    }

    /// Her forefoot's station under it, her stem's over its head; NaN for no swept stem.
    pub(crate) fn stem_x(&self, y: f64) -> f64 {
        if !self.clipper {
            return f64::NAN;
        }
        let share = ((y - self.forefoot) / (self.stem_head - self.forefoot)).clamp(0.0, 1.0);
        self.stem_from + (self.stem_to - self.stem_from) * share.powf(SWEEP)
    }

    /// Stations put in at most END_STEP apart; returns where `to` now is.
    fn refine(&mut self, from: usize, to: usize, fair: bool) -> usize {
        let stations = self.stations.clone();
        let lines = self.lines.clone();
        let mut added = 0;
        let mut station = to;
        while station > from {
            let aft = self.stations[station - 1];
            let fore = self.stations[station];
            let parts = ((fore - aft) / END_STEP).ceil() as i64;

            // A step in her sheer is drawn halfway between its stations (HullDrawing): kept so.
            if fair
                && ((top(&self.lines[0][station - 1]) - top(&self.lines[0][station])).abs() > LEVEL
                    || (top(&self.lines[1][station - 1]) - top(&self.lines[1][station])).abs()
                        > LEVEL)
            {
                station -= 1;
                continue;
            }

            let before = station.saturating_sub(2);
            let after = (station + 1).min(stations.len() - 1);
            let xs = [stations[before], aft, fore, stations[after]];
            let mut part = parts - 1;
            while part >= 1 {
                let share = part as f64 / parts as f64;
                let blended: [Vec<Vec2>; 2] = std::array::from_fn(|side| {
                    let four = [
                        &lines[side][before],
                        &lines[side][station - 1],
                        &lines[side][station],
                        &lines[side][after],
                    ];
                    if fair {
                        fair_line(four, xs, share)
                    } else {
                        blend(four[1], four[2], share)
                    }
                });

                self.stations.insert(station, aft + (fore - aft) * share);
                let [starboard, port] = blended;
                self.lines[0].insert(station, starboard);
                self.lines[1].insert(station, port);
                added += 1;
                part -= 1;
            }
            station -= 1;
        }
        to + added
    }

    /// Side 1 for starboard, -1 for port; keel up to sheer.
    pub fn side(outline: &[Vec2], side: f64) -> Vec<Vec2> {
        let count = outline.len();
        let mut points: Vec<Vec2> = Vec::new();
        for step in 0..count {
            let point = outline[if side > 0.0 {
                step
            } else {
                (count - step) % count
            }];
            if let Some(&before) = points.last() {
                let climbs = point.y > before.y + LEVEL;
                let stands_out =
                    point.y >= before.y - LEVEL && point.x * side >= before.x * side - LEVEL;
                if (!climbs && !stands_out) || point.x * side < -LEVEL {
                    break;
                }
            }
            points.push(point);
        }

        if points[0].x.abs() > LEVEL {
            points.insert(0, Vec2::new(0.0, points[0].y));
        }
        points
    }

    fn past_ends(&self, x: f64) -> bool {
        x < self.stations[0] || x > self.stations[self.stations.len() - 1]
    }

    /// `way` 1 starboard, -1 port; NaN past her ends, keel or sheer.
    pub fn breadth(&self, x: f64, y: f64, way: i32) -> f64 {
        if self.past_ends(x) {
            return f64::NAN;
        }
        let fore = self.fore(x);
        let side = if way > 0 { 0 } else { 1 };
        let aft_reach = self.line_at(side, fore - 1, y, way);
        let fore_reach = self.line_at(side, fore, y, way);
        let share = self.share(x, fore);
        if aft_reach.is_nan() || fore_reach.is_nan() {
            return if share <= 0.5 { aft_reach } else { fore_reach };
        }
        aft_reach + (fore_reach - aft_reach) * share
    }

    /// Her widest at `x` from `waterline` to half way up to `sheer`: what the sea meets as she settles.
    pub fn widest(&self, x: f64, waterline: f64, sheer: f64) -> f64 {
        let up = [0.0, 0.25, 0.5].map(|up| waterline + (sheer - waterline).max(0.0) * up);
        let sides = up.into_iter().flat_map(|y| [(y, 1), (y, -1)]);
        sides
            .map(|(y, way)| self.breadth(x, y, way).abs())
            .filter(|wide| wide.is_finite())
            .fold(0.0, f64::max)
    }

    /// Whether `breadth` is a number, without walking her lines: her eaves ask it of every point.
    pub fn reaches(&self, x: f64, y: f64, way: i32) -> bool {
        let stations = &self.stations;
        if x < stations[0] || x > stations[stations.len() - 1] {
            return false;
        }
        let fore = self.fore(x);
        self.reaches_between(fore, self.share(x, fore), y, way)
    }

    /// Asked millions of times on a Titanic: stations searched once for both (Eaves.OpenAir).
    pub(crate) fn over_keel_clear(&self, x: f64, y: f64, way: i32) -> bool {
        let stations = &self.stations;
        let x = x.clamp(stations[0], stations[stations.len() - 1]);
        if x < stations[0] || x > stations[stations.len() - 1] || x.is_nan() {
            return false;
        }
        let fore = self.fore(x);
        let share = self.share(x, fore);
        let keel = self.keel_between(fore, share);
        !keel.is_nan() && y > keel && !self.reaches_between(fore, share, y, way)
    }

    fn reaches_between(&self, fore: usize, share: f64, y: f64, way: i32) -> bool {
        let side = if way > 0 { 0 } else { 1 };
        let aft_reaches = self.reached(side, fore - 1, y);
        let fore_reaches = self.reached(side, fore, y);
        if aft_reaches && fore_reaches {
            return true;
        }
        if share <= 0.5 {
            aft_reaches
        } else {
            fore_reaches
        }
    }

    fn reached(&self, side: usize, station: usize, y: f64) -> bool {
        self.lines[side][station].len() > 1
            && y >= self.lowest[side][station]
            && y <= self.highest[side][station]
    }

    /// The higher of the two stations' sheers about x; NaN past her ends.
    pub fn sheer(&self, x: f64) -> f64 {
        if x < self.stations[0] || x > self.stations[self.stations.len() - 1] {
            return f64::NAN;
        }
        let fore = self.fore(x);

        // Read in place: every point of hers in none of her cells asks it (DrawnCellAt).
        let mut top = f64::NEG_INFINITY;
        for side in &self.lines {
            top = top.max(side[fore - 1][side[fore - 1].len() - 1].y);
            top = top.max(side[fore][side[fore].len() - 1].y);
        }
        top
    }

    /// NaN past her ends.
    pub fn keel(&self, x: f64) -> f64 {
        if self.past_ends(x) {
            return f64::NAN;
        }
        let fore = self.fore(x);
        self.keel_between(fore, self.share(x, fore))
    }

    fn keel_between(&self, fore: usize, share: f64) -> f64 {
        let aft_keel = self.lines[0][fore - 1][0].y;
        let fore_keel = self.lines[0][fore][0].y;
        aft_keel + (fore_keel - aft_keel) * share
    }

    /// How far `x` lies from the station before `fore` to it.
    fn share(&self, x: f64, fore: usize) -> f64 {
        let (aft, fore) = (self.stations[fore - 1], self.stations[fore]);
        match fore > aft {
            true => (x - aft) / (fore - aft),
            false => 0.0,
        }
    }

    /// From the second on, by halves: a long ship has hundreds, asked at every point sorted.
    pub(crate) fn fore(&self, x: f64) -> usize {
        let stations = &self.stations;
        let mut low = 1;
        let mut high = stations.len() - 1;
        while low < high {
            let middle = (low + high) / 2;
            if stations[middle] < x {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    /// The height a line up from her keel first comes so far out; None where it never does.
    pub(crate) fn under(line: &[Vec2], reach: f64) -> Option<f64> {
        line.windows(2).find_map(|pair| {
            let (from, to) = (pair[0].x.abs(), pair[1].x.abs());
            let share = (reach - from) / (to - from).max(BEYOND);
            (from <= reach && reach <= to).then(|| pair[0].y + (pair[1].y - pair[0].y) * share)
        })
    }

    /// NaN where the line does not reach the height.
    pub fn at(line: &[Vec2], y: f64, side: f64) -> f64 {
        let mut outermost = f64::NAN;
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (a.y - y) * (b.y - y) > 0.0 {
                continue;
            }
            let z = if (b.y - a.y).abs() < 1e-9 {
                (a.x * side).max(b.x * side)
            } else {
                (a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y)) * side
            };
            outermost = if outermost.is_nan() {
                z
            } else {
                outermost.max(z)
            };
        }
        outermost
    }
}

/// A quarter ellipse, never further out than her data's line stands there.
fn rounded(cut: &[Vec2], data: &[Vec2], rise: f64) -> Vec<Vec2> {
    let bottom = cut[0].y;
    let knee = bottom + rise;
    if rise <= LEVEL || knee >= top(cut) - LEVEL {
        return cut.to_vec();
    }

    let side = SimMath::sign(outermost(data));
    let reach = HullShape::at(cut, knee, side);
    if reach.is_nan() || reach <= LEVEL {
        return cut.to_vec();
    }

    let mut points = Vec::new();
    for step in 0..=BILGE {
        let angle = PI * 0.5 * step as f64 / BILGE as f64;
        let y = bottom + rise * (1.0 - angle.cos());
        let mut z = reach * angle.sin();
        let bound = HullShape::at(data, y, side);
        if !bound.is_nan() {
            z = z.min(bound);
        }
        points.push(Vec2::new(z.max(0.0) * side, y));
    }

    points.extend(cut.iter().copied().filter(|p| p.y > knee + LEVEL));
    points
}

fn blend_heights(one: &[Vec2], other: &[Vec2], foot: f64, top: f64) -> Vec<f64> {
    let mut heights = vec![foot, top];
    for line in [one, other] {
        for point in line {
            if point.y > foot && point.y < top {
                heights.push(point.y);
            }
        }
    }
    sorted_set(heights)
}

/// Which side of her a line between two is on, its foot, and the heights it is worked out at.
fn blended_over(one: &[Vec2], other: &[Vec2], share: f64) -> (f64, f64, Vec<f64>) {
    let side = if widest(one) > LEVEL {
        SimMath::sign(outermost(one))
    } else {
        SimMath::sign(outermost(other))
    };
    let foot = one[0].y + (other[0].y - one[0].y) * share;
    let top = top(one).min(top(other));
    (side, foot, blend_heights(one, other, foot, top))
}

fn blend(one: &[Vec2], other: &[Vec2], share: f64) -> Vec<Vec2> {
    let (side, foot, heights) = blended_over(one, other, share);

    let mut blended = vec![Vec2::new(0.0, foot)];
    for y in heights {
        let a = HullShape::at(one, y, side);
        let b = HullShape::at(other, y, side);
        let a = if a.is_nan() { 0.0 } else { a };
        let b = if b.is_nan() { 0.0 } else { b };
        let z = a + (b - a) * share;
        blended.push(Vec2::new(z.max(0.0) * side, y));
    }
    blended
}

/// As her shell is drawn there: the knuckles both lines share, and the rest as far up either.
fn drawn_between(one: &[Vec2], other: &[Vec2], share: f64) -> Vec<Vec2> {
    let mut line = vec![one[0] + (other[0] - one[0]) * share];
    let mut feet = (0, 0);
    for head in 1..one.len() {
        let same = |at: &usize| (other[*at].y - one[head].y).abs() < LEVEL;
        let meets = if head + 1 == one.len() {
            Some(other.len() - 1)
        } else {
            (feet.1 + 1..other.len() - 1).find(same)
        };
        let Some(meets) = meets else {
            continue;
        };
        let (one, other) = (&one[feet.0..=head], &other[feet.1..=meets]);
        let ups = shares(one, other).into_iter().skip(1);
        line.extend(ups.map(|up| {
            let (from, to) = (along(one, up), along(other, up));
            from + (to - from) * share
        }));
        feet = (head, meets);
    }
    line
}

/// Drops the corner of a line's level foot, straight from her middle to the next point up.
fn sharpen(line: &mut Vec<Vec2>) {
    if line.len() > 2 && (line[1].y - line[0].y).abs() < 1e-6 {
        line.remove(1);
    }
}

/// How far up either line each point of both is, 0 to 1.
pub(crate) fn shares(one: &[Vec2], other: &[Vec2]) -> Vec<f64> {
    let mut found = vec![0.0, 1.0];
    for line in [one, other] {
        let total = length(line);
        let mut reach = 0.0;
        let mut index = 1;
        while index + 1 < line.len() && total > 0.0 {
            reach += line[index].distance_to(line[index - 1]);
            found.push(reach / total);
            index += 1;
        }
    }
    found.sort_by(f64::total_cmp);
    let mut shares = vec![0.0];
    for share in found {
        if share - shares[shares.len() - 1] > 1e-6 && share < 1.0 - 1e-6 {
            shares.push(share);
        }
    }
    shares.push(1.0);
    shares
}

pub(crate) fn length(line: &[Vec2]) -> f64 {
    line.windows(2).map(|w| w[1].distance_to(w[0])).sum()
}

pub(crate) fn along(line: &[Vec2], share: f64) -> Vec2 {
    let mut reach = length(line) * share;
    for index in 1..line.len() {
        let span = line[index].distance_to(line[index - 1]);
        if reach <= span || index == line.len() - 1 {
            return if span > 0.0 {
                line[index - 1] + (line[index] - line[index - 1]) * (reach / span).min(1.0)
            } else {
                line[index]
            };
        }
        reach -= span;
    }
    line[0]
}

/// As `blend`, each breadth on a monotone cubic (Fritsch and Carlson) through all four.
fn fair_line(four: [&Vec<Vec2>; 4], xs: [f64; 4], share: f64) -> Vec<Vec2> {
    let one = four[1];
    let other = four[2];
    let (side, foot, heights) = blended_over(one, other, share);

    let span = xs[2] - xs[1];
    let mut faired = vec![Vec2::new(0.0, foot)];
    let mut v = [0.0; 4];
    for y in heights {
        for at in 0..4 {
            let reach = HullShape::at(four[at], y, side);
            v[at] = if reach.is_nan() { 0.0 } else { reach };
        }

        let slope = if span > LEVEL {
            (v[2] - v[1]) / span
        } else {
            0.0
        };
        let aft_slope = if xs[1] - xs[0] > LEVEL {
            (v[1] - v[0]) / (xs[1] - xs[0])
        } else {
            slope
        };
        let fore_slope = if xs[3] - xs[2] > LEVEL {
            (v[3] - v[2]) / (xs[3] - xs[2])
        } else {
            slope
        };
        let m1 = tangent(aft_slope, slope);
        let m2 = tangent(slope, fore_slope);
        let t = share;
        let t2 = t * t;
        let t3 = t2 * t;
        let mut z = (2.0 * t3 - 3.0 * t2 + 1.0) * v[1]
            + (t3 - 2.0 * t2 + t) * span * m1
            + (-2.0 * t3 + 3.0 * t2) * v[2]
            + (t3 - t2) * span * m2;
        // Out to her straight loft at least, so nothing within her stands past her.
        z = v[1].max(v[2]).min((v[1] + (v[2] - v[1]) * share).max(z));
        faired.push(Vec2::new(z * side, y));
    }
    faired
}

/// None where the slopes turn, else their harmonic mean.
fn tangent(before: f64, after: f64) -> f64 {
    if before * after <= 0.0 {
        0.0
    } else {
        2.0 * before * after / (before + after)
    }
}

fn outermost(line: &[Vec2]) -> f64 {
    let mut outermost = line[0];
    for &point in line {
        if point.x.abs() > outermost.x.abs() {
            outermost = point;
        }
    }
    outermost.x
}

fn cut(line: &[Vec2], height: f64) -> Vec<Vec2> {
    let height = height.min(top(line) - LEVEL);
    if height <= line[0].y + LEVEL {
        return line.to_vec();
    }

    let mut points = vec![Vec2::new(0.0, height)];
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.y <= height {
            continue;
        }
        // A corner at the height itself is kept: without it the line would slant past it.
        if a.y <= height {
            let at = (height - a.y) / (b.y - a.y);
            points.push(Vec2::new(a.x + (b.x - a.x) * at, height));
        }
        points.push(b);
    }
    points
}

fn cornered(line: &[Vec2], height: f64) -> Vec<Vec2> {
    for index in 1..line.len() {
        let a = line[index - 1];
        let b = line[index];
        if a.y < height - LEVEL && b.y > height + LEVEL {
            let at = (height - a.y) / (b.y - a.y);
            let mut points = line.to_vec();
            points.insert(index, Vec2::new(a.x + (b.x - a.x) * at, height));
            return points;
        }
    }
    line.to_vec()
}

fn top(line: &[Vec2]) -> f64 {
    line[line.len() - 1].y
}

fn widest(line: &[Vec2]) -> f64 {
    line.iter().fold(0.0, |w: f64, p| w.max(p.x.abs()))
}

/// A counter's or a bow's under her forecastle, which her data has as a pod and no more.
fn closed(line: &[Vec2]) -> bool {
    let top = line[line.len() - 1];
    line.len() > 2 && top.x.abs() < LEVEL && top.y > line[0].y + LEVEL
}

/// Closed end sections carried up to the next whole section's sheer; true if her stern was.
fn lift(lines: &mut [Vec<Vec2>], way: f64) -> bool {
    let mut aft = 0;
    while aft < lines.len() && closed(&lines[aft]) {
        aft += 1;
    }
    if aft == lines.len() {
        return false;
    }

    let mut fore = lines.len() - 1;
    while fore > aft && closed(&lines[fore]) {
        fore -= 1;
    }

    for index in 0..aft {
        lines[index] = lifted(&lines[index], &lines[aft], way);
    }
    for index in fore + 1..lines.len() {
        lines[index] = lifted(&lines[index], &lines[fore], way);
    }
    aft > 0
}

fn lifted(line: &[Vec2], inboard: &[Vec2], way: f64) -> Vec<Vec2> {
    let mut widest = 0;
    for index in 1..line.len() {
        // The last of the points that stand as far out as any: the top of her side there.
        if line[index].x.abs() >= line[widest].x.abs() - LEVEL {
            widest = index;
        }
    }

    let sheer = inboard[inboard.len() - 1];
    if sheer.y <= line[widest].y + LEVEL {
        return line.to_vec();
    }

    let widest_out = line[widest].x.abs();
    let top = widest_out + (sheer.x.abs() - widest_out).max(0.0) * FLARE;
    let mut points: Vec<Vec2> = line[..=widest].to_vec();
    points.push(Vec2::new(top * way, sheer.y));
    points
}

fn narrowed(line: &[Vec2], share: f64) -> Vec<Vec2> {
    line.iter().map(|p| Vec2::new(p.x * share, p.y)).collect()
}

pub(crate) fn crossing(under: Vec2, over: Vec2, height: f64) -> Vec2 {
    under + (over - under) * ((height - under.y) / (over.y - under.y))
}

pub(crate) fn below(line: &[Vec2], height: f64) -> Vec<Vec2> {
    let mut kept = vec![line[0]];
    for index in 1..line.len() {
        if line[index].y > height + LEVEL {
            let under = line[index - 1];
            if line[index].y > under.y {
                kept.push(crossing(under, line[index], height));
            }
            break;
        }
        kept.push(line[index]);
    }
    kept
}

fn boot_girth(line: &[Vec2], boot: f64) -> f64 {
    length(&split(line, boot).0)
}

/// Its girth down from her boot line, or how high it stands over that: one from station to station.
pub(crate) fn foot_v(line: &[Vec2], boot: f64) -> f64 {
    if line[0].y > boot {
        line[0].y - boot
    } else {
        -boot_girth(line, boot)
    }
}

/// The v her paint has at a height up her side, as `into` lays it; `way` 1 starboard, -1 port.
pub fn paint_v(shape: &HullShape, x: f64, y: f64, way: i32, boot: f64) -> f64 {
    let fore = shape.fore(x);
    let (from, to) = (shape.stations[fore - 1], shape.stations[fore]);
    let lines = &shape.lines[usize::from(way < 0)];
    let ends = [&lines[fore - 1], &lines[fore]];
    let [aft_v, fore_v] = ends.map(|line| foot_v(line, boot) + length(&below(line, y)));
    let share = if to > from {
        ((x - from) / (to - from)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    aft_v + (fore_v - aft_v) * share
}

pub(crate) fn above(line: &[Vec2], height: f64) -> Vec<Vec2> {
    let mut kept = Vec::new();
    for index in 1..line.len() {
        if line[index].y <= height + LEVEL {
            continue;
        }
        if kept.is_empty() {
            let under = line[index - 1];
            kept.push(if line[index].y > under.y {
                crossing(under, line[index], height)
            } else {
                under
            });
        }
        kept.push(line[index]);
    }
    kept
}

pub(crate) fn split(line: &[Vec2], boot: f64) -> (Vec<Vec2>, Vec<Vec2>) {
    let mut under = below(line, boot);
    let mut over = above(line, boot);
    if over.is_empty() {
        over = vec![under[under.len() - 1]];
    }
    if line[0].y > boot {
        under = vec![line[0]];
        over = line.to_vec();
    }
    (under, over)
}
